//! Word 2021+ / Microsoft 365 OOXML DOCX exporter.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Cursor, Write};
use std::path::Path;

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::export::ExportReport;
use crate::model::{AttachmentKind, Edge, MapDocument, Node};
use crate::ops::{OutlineItem, project_outline};
use crate::rich_content::CURATED_ICONS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Level4Mode {
    #[default]
    MultilevelList,
    Headings,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocxExportOptions {
    pub level4_mode: Level4Mode,
    pub apply_map_font: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DocxPreset {
    #[default]
    EssayOutline,
    BulletPlan,
    SelectedBranch {
        root_node_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FullDocxExportOptions {
    pub preset: DocxPreset,
    pub level4_mode: Level4Mode,
    pub apply_map_font: bool,
    pub include_notes: bool,
    pub include_images: bool,
    pub include_cross_links: bool,
    pub include_detached: bool,
    pub include_tags_and_icons: bool,
}

impl From<&DocxExportOptions> for FullDocxExportOptions {
    fn from(basic: &DocxExportOptions) -> Self {
        Self {
            level4_mode: basic.level4_mode,
            apply_map_font: basic.apply_map_font,
            ..Default::default()
        }
    }
}

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("XML generation error: {0}")]
    Xml(String),
    #[error("invalid document for export: {0}")]
    InvalidDocument(String),
}

struct EmbeddedImage {
    rel_id: String,
    media_name: String,
    ext: String,
    content_type: String,
    bytes: Vec<u8>,
    alt_text: String,
    doc_pr_id: usize,
}

const ROOT_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

fn build_content_types_xml(images: &[EmbeddedImage]) -> String {
    let mut extra_types = String::new();
    let mut seen_exts = HashSet::new();
    for img in images {
        if seen_exts.insert(img.ext.as_str()) {
            extra_types.push_str(&format!(
                r#"  <Default Extension="{}" ContentType="{}"/>
"#,
                img.ext, img.content_type
            ));
        }
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
{extra_types}  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
  <Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
  <Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/>
</Types>"#
    )
}

fn build_document_rels_xml(images: &[EmbeddedImage]) -> String {
    let mut extra_rels = String::new();
    for img in images {
        extra_rels.push_str(&format!(
            r#"  <Relationship Id="{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/{}"/>
"#,
            img.rel_id, img.media_name
        ));
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering" Target="numbering.xml"/>
{extra_rels}</Relationships>"#
    )
}

fn resolve_map_font(doc: &MapDocument) -> Option<&str> {
    if let Some(root) = doc.nodes.iter().find(|n| n.id == doc.root_node_id)
        && let Some(font) = root.style.as_ref().and_then(|s| s.font_family.as_deref())
    {
        return Some(font);
    }
    doc.nodes
        .iter()
        .find_map(|n| n.style.as_ref().and_then(|s| s.font_family.as_deref()))
}

fn project_subtree_outline(doc: &MapDocument, start_id: &str) -> Vec<OutlineItem> {
    let nodes_by_id: HashMap<&str, &Node> = doc.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut children_by_parent: HashMap<&str, Vec<(u32, &str)>> = HashMap::new();
    for edge in &doc.edges {
        if let Edge::Child {
            source,
            target,
            order,
            ..
        } = edge
        {
            children_by_parent
                .entry(source.as_str())
                .or_default()
                .push((*order, target.as_str()));
        }
    }
    for kids in children_by_parent.values_mut() {
        kids.sort_by_key(|(order, target)| (*order, *target));
    }

    struct SubtreeWalker<'a> {
        nodes_by_id: HashMap<&'a str, &'a Node>,
        children_by_parent: HashMap<&'a str, Vec<(u32, &'a str)>>,
        visited: HashSet<&'a str>,
        out: Vec<OutlineItem>,
    }

    impl<'a> SubtreeWalker<'a> {
        fn walk(
            &mut self,
            node_id: &'a str,
            level: usize,
            sibling_position: usize,
            sibling_count: usize,
        ) {
            if !self.visited.insert(node_id) {
                return;
            }
            let Some(node) = self.nodes_by_id.get(node_id) else {
                return;
            };
            self.out.push(OutlineItem {
                node_id: node.id.clone(),
                text: node.text.clone(),
                level,
                sibling_position,
                sibling_count,
                is_detached: false,
            });
            if let Some(kids) = self.children_by_parent.get(node_id).cloned() {
                let total = kids.len();
                for (idx, (_, child_id)) in kids.into_iter().enumerate() {
                    self.walk(child_id, level + 1, idx + 1, total);
                }
            }
        }
    }

    let mut walker = SubtreeWalker {
        nodes_by_id,
        children_by_parent,
        visited: HashSet::new(),
        out: Vec::new(),
    };
    walker.walk(start_id, 0, 1, 1);
    walker.out
}

fn format_node_display_text(node: &Node, include_tags_and_icons: bool) -> String {
    if !include_tags_and_icons {
        return node.text.clone();
    }
    let mut parts = Vec::new();
    if let Some(icon_id) = node.icon.as_deref()
        && let Some(icon) = CURATED_ICONS.iter().find(|entry| entry.id == icon_id)
    {
        parts.push(format!("[{}]", icon.label));
    }
    parts.push(node.text.clone());
    if let Some(tags) = node.metadata.as_ref().and_then(|m| m.tags.as_deref())
        && !tags.is_empty()
    {
        parts.push(format!("(Tags: {})", tags.join(", ")));
    }
    parts.join(" ")
}

fn build_styles_xml(override_font: Option<&str>) -> Result<String, ExportError> {
    let mut writer = Writer::new(Vec::new());
    let map_err = |e: std::io::Error| ExportError::Xml(e.to_string());

    writer
        .write_event(Event::Decl(BytesDecl::new(
            "1.0",
            Some("UTF-8"),
            Some("yes"),
        )))
        .map_err(map_err)?;

    let mut styles = BytesStart::new("w:styles");
    styles.push_attribute((
        "xmlns:w",
        "http://schemas.openxmlformats.org/wordprocessingml/2006/main",
    ));
    writer.write_event(Event::Start(styles)).map_err(map_err)?;

    if let Some(font) = override_font {
        writer
            .write_event(Event::Start(BytesStart::new("w:docDefaults")))
            .map_err(map_err)?;
        writer
            .write_event(Event::Start(BytesStart::new("w:rPrDefault")))
            .map_err(map_err)?;
        writer
            .write_event(Event::Start(BytesStart::new("w:rPr")))
            .map_err(map_err)?;
        let mut rfonts = BytesStart::new("w:rFonts");
        rfonts.push_attribute(("w:ascii", font));
        rfonts.push_attribute(("w:hAnsi", font));
        rfonts.push_attribute(("w:cs", font));
        writer.write_event(Event::Empty(rfonts)).map_err(map_err)?;
        writer
            .write_event(Event::End(BytesEnd::new("w:rPr")))
            .map_err(map_err)?;
        writer
            .write_event(Event::End(BytesEnd::new("w:rPrDefault")))
            .map_err(map_err)?;
        writer
            .write_event(Event::End(BytesEnd::new("w:docDefaults")))
            .map_err(map_err)?;
    }

    struct StyleSpec<'a> {
        id: &'a str,
        name: &'a str,
        is_default: bool,
        outline_lvl: Option<usize>,
        size_half_pts: Option<&'a str>,
        bold: bool,
    }

    let write_style = |w: &mut Writer<Vec<u8>>, spec: StyleSpec<'_>| -> Result<(), ExportError> {
        let mut st = BytesStart::new("w:style");
        st.push_attribute(("w:type", "paragraph"));
        st.push_attribute(("w:styleId", spec.id));
        if spec.is_default {
            st.push_attribute(("w:default", "1"));
        }
        w.write_event(Event::Start(st)).map_err(map_err)?;

        let mut nm = BytesStart::new("w:name");
        nm.push_attribute(("w:val", spec.name));
        w.write_event(Event::Empty(nm)).map_err(map_err)?;

        if let Some(lvl) = spec.outline_lvl {
            w.write_event(Event::Start(BytesStart::new("w:pPr")))
                .map_err(map_err)?;
            let mut ol = BytesStart::new("w:outlineLvl");
            let lvl_str = lvl.to_string();
            ol.push_attribute(("w:val", lvl_str.as_str()));
            w.write_event(Event::Empty(ol)).map_err(map_err)?;
            w.write_event(Event::End(BytesEnd::new("w:pPr")))
                .map_err(map_err)?;
        }

        if spec.size_half_pts.is_some() || spec.bold {
            w.write_event(Event::Start(BytesStart::new("w:rPr")))
                .map_err(map_err)?;
            if spec.bold {
                w.write_event(Event::Empty(BytesStart::new("w:b")))
                    .map_err(map_err)?;
            }
            if let Some(sz) = spec.size_half_pts {
                let mut sz_el = BytesStart::new("w:sz");
                sz_el.push_attribute(("w:val", sz));
                w.write_event(Event::Empty(sz_el)).map_err(map_err)?;
            }
            w.write_event(Event::End(BytesEnd::new("w:rPr")))
                .map_err(map_err)?;
        }

        w.write_event(Event::End(BytesEnd::new("w:style")))
            .map_err(map_err)?;
        Ok(())
    };

    write_style(
        &mut writer,
        StyleSpec {
            id: "Normal",
            name: "Normal",
            is_default: true,
            outline_lvl: None,
            size_half_pts: Some("22"),
            bold: false,
        },
    )?;
    write_style(
        &mut writer,
        StyleSpec {
            id: "Title",
            name: "Title",
            is_default: false,
            outline_lvl: None,
            size_half_pts: Some("52"),
            bold: true,
        },
    )?;
    write_style(
        &mut writer,
        StyleSpec {
            id: "ListParagraph",
            name: "List Paragraph",
            is_default: false,
            outline_lvl: None,
            size_half_pts: None,
            bold: false,
        },
    )?;

    let heading_sizes = ["32", "28", "24", "22", "22", "22", "20", "20", "20"];
    for (idx, sz) in heading_sizes.iter().enumerate() {
        let lvl = idx + 1;
        let style_id = format!("Heading{lvl}");
        let style_name = format!("heading {lvl}");
        write_style(
            &mut writer,
            StyleSpec {
                id: &style_id,
                name: &style_name,
                is_default: false,
                outline_lvl: Some(idx),
                size_half_pts: Some(sz),
                bold: true,
            },
        )?;
    }

    writer
        .write_event(Event::End(BytesEnd::new("w:styles")))
        .map_err(map_err)?;

    String::from_utf8(writer.into_inner()).map_err(|e| ExportError::Xml(e.to_string()))
}

fn build_numbering_xml() -> String {
    let mut levels = String::new();
    let bullets = ["•", "◦", "▪"];
    for ilvl in 0..9 {
        let indent = 720 * (ilvl + 1);
        let bullet = bullets[ilvl % bullets.len()];
        levels.push_str(&format!(
            r#"    <w:lvl w:ilvl="{ilvl}">
      <w:start w:val="1"/>
      <w:numFmt w:val="bullet"/>
      <w:lvlText w:val="{bullet}"/>
      <w:lvlJc w:val="left"/>
      <w:pPr>
        <w:ind w:left="{indent}" w:hanging="360"/>
      </w:pPr>
    </w:lvl>
"#
        ));
    }

    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:abstractNum w:abstractNumId="1">
    <w:multiLevelType w:val="multilevel"/>
{levels}  </w:abstractNum>
  <w:num w:numId="1">
    <w:abstractNumId w:val="1"/>
  </w:num>
</w:numbering>"#
    )
}

fn write_styled_paragraph(
    writer: &mut Writer<Vec<u8>>,
    style_id: &str,
    list_ilvl: Option<usize>,
    indent_left_twips: Option<u32>,
    text: &str,
) -> Result<(), ExportError> {
    let map_err = |e: std::io::Error| ExportError::Xml(e.to_string());

    writer
        .write_event(Event::Start(BytesStart::new("w:p")))
        .map_err(map_err)?;
    writer
        .write_event(Event::Start(BytesStart::new("w:pPr")))
        .map_err(map_err)?;

    let mut ps = BytesStart::new("w:pStyle");
    ps.push_attribute(("w:val", style_id));
    writer.write_event(Event::Empty(ps)).map_err(map_err)?;

    if let Some(ilvl) = list_ilvl {
        writer
            .write_event(Event::Start(BytesStart::new("w:numPr")))
            .map_err(map_err)?;
        let ilvl_str = ilvl.min(8).to_string();
        let mut ilvl_el = BytesStart::new("w:ilvl");
        ilvl_el.push_attribute(("w:val", ilvl_str.as_str()));
        writer.write_event(Event::Empty(ilvl_el)).map_err(map_err)?;
        let mut num_id = BytesStart::new("w:numId");
        num_id.push_attribute(("w:val", "1"));
        writer.write_event(Event::Empty(num_id)).map_err(map_err)?;
        writer
            .write_event(Event::End(BytesEnd::new("w:numPr")))
            .map_err(map_err)?;
    }

    if let Some(left) = indent_left_twips {
        let left_str = left.to_string();
        let mut ind = BytesStart::new("w:ind");
        ind.push_attribute(("w:left", left_str.as_str()));
        writer.write_event(Event::Empty(ind)).map_err(map_err)?;
    }

    writer
        .write_event(Event::End(BytesEnd::new("w:pPr")))
        .map_err(map_err)?;

    writer
        .write_event(Event::Start(BytesStart::new("w:r")))
        .map_err(map_err)?;
    let mut t = BytesStart::new("w:t");
    t.push_attribute(("xml:space", "preserve"));
    writer.write_event(Event::Start(t)).map_err(map_err)?;
    writer
        .write_event(Event::Text(BytesText::new(text)))
        .map_err(map_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:t")))
        .map_err(map_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:r")))
        .map_err(map_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:p")))
        .map_err(map_err)?;

    Ok(())
}

fn write_image_paragraph(
    writer: &mut Writer<Vec<u8>>,
    img: &EmbeddedImage,
) -> Result<(), ExportError> {
    let map_err = |e: std::io::Error| ExportError::Xml(e.to_string());
    let id_str = img.doc_pr_id.to_string();

    writer
        .write_event(Event::Start(BytesStart::new("w:p")))
        .map_err(map_err)?;
    writer
        .write_event(Event::Start(BytesStart::new("w:r")))
        .map_err(map_err)?;
    writer
        .write_event(Event::Start(BytesStart::new("w:drawing")))
        .map_err(map_err)?;

    let mut inline = BytesStart::new("wp:inline");
    inline.push_attribute(("distT", "0"));
    inline.push_attribute(("distB", "0"));
    inline.push_attribute(("distL", "0"));
    inline.push_attribute(("distR", "0"));
    writer.write_event(Event::Start(inline)).map_err(map_err)?;

    let mut extent = BytesStart::new("wp:extent");
    extent.push_attribute(("cx", "3657600"));
    extent.push_attribute(("cy", "2743200"));
    writer.write_event(Event::Empty(extent)).map_err(map_err)?;

    let mut doc_pr = BytesStart::new("wp:docPr");
    doc_pr.push_attribute(("id", id_str.as_str()));
    doc_pr.push_attribute(("name", img.media_name.as_str()));
    doc_pr.push_attribute(("descr", img.alt_text.as_str()));
    writer.write_event(Event::Empty(doc_pr)).map_err(map_err)?;

    let mut graphic = BytesStart::new("a:graphic");
    graphic.push_attribute((
        "xmlns:a",
        "http://schemas.openxmlformats.org/drawingml/2006/main",
    ));
    writer.write_event(Event::Start(graphic)).map_err(map_err)?;

    let mut graphic_data = BytesStart::new("a:graphicData");
    graphic_data.push_attribute((
        "uri",
        "http://schemas.openxmlformats.org/drawingml/2006/picture",
    ));
    writer
        .write_event(Event::Start(graphic_data))
        .map_err(map_err)?;

    let mut pic = BytesStart::new("pic:pic");
    pic.push_attribute((
        "xmlns:pic",
        "http://schemas.openxmlformats.org/drawingml/2006/picture",
    ));
    writer.write_event(Event::Start(pic)).map_err(map_err)?;

    writer
        .write_event(Event::Start(BytesStart::new("pic:nvPicPr")))
        .map_err(map_err)?;
    let mut c_nv_pr = BytesStart::new("pic:cNvPr");
    c_nv_pr.push_attribute(("id", id_str.as_str()));
    c_nv_pr.push_attribute(("name", img.media_name.as_str()));
    c_nv_pr.push_attribute(("descr", img.alt_text.as_str()));
    writer.write_event(Event::Empty(c_nv_pr)).map_err(map_err)?;
    writer
        .write_event(Event::Empty(BytesStart::new("pic:cNvPicPr")))
        .map_err(map_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("pic:nvPicPr")))
        .map_err(map_err)?;

    writer
        .write_event(Event::Start(BytesStart::new("pic:blipFill")))
        .map_err(map_err)?;
    let mut blip = BytesStart::new("a:blip");
    blip.push_attribute(("r:embed", img.rel_id.as_str()));
    writer.write_event(Event::Empty(blip)).map_err(map_err)?;
    writer
        .write_event(Event::Start(BytesStart::new("a:stretch")))
        .map_err(map_err)?;
    writer
        .write_event(Event::Empty(BytesStart::new("a:fillRect")))
        .map_err(map_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("a:stretch")))
        .map_err(map_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("pic:blipFill")))
        .map_err(map_err)?;

    writer
        .write_event(Event::Start(BytesStart::new("pic:spPr")))
        .map_err(map_err)?;
    let mut prst = BytesStart::new("a:prstGeom");
    prst.push_attribute(("prst", "rect"));
    writer.write_event(Event::Start(prst)).map_err(map_err)?;
    writer
        .write_event(Event::Empty(BytesStart::new("a:avLst")))
        .map_err(map_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("a:prstGeom")))
        .map_err(map_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("pic:spPr")))
        .map_err(map_err)?;

    writer
        .write_event(Event::End(BytesEnd::new("pic:pic")))
        .map_err(map_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("a:graphicData")))
        .map_err(map_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("a:graphic")))
        .map_err(map_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("wp:inline")))
        .map_err(map_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:drawing")))
        .map_err(map_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:r")))
        .map_err(map_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:p")))
        .map_err(map_err)?;
    Ok(())
}

fn image_ext_and_mime(mime: &str, filename: &str) -> (&'static str, &'static str) {
    let lower = mime.to_ascii_lowercase();
    if lower.contains("jpeg")
        || lower.contains("jpg")
        || filename.to_ascii_lowercase().ends_with(".jpg")
        || filename.to_ascii_lowercase().ends_with(".jpeg")
    {
        ("jpeg", "image/jpeg")
    } else if lower.contains("gif") || filename.to_ascii_lowercase().ends_with(".gif") {
        ("gif", "image/gif")
    } else {
        ("png", "image/png")
    }
}

pub fn export_docx_with_assets(
    doc: &MapDocument,
    assets: &BTreeMap<String, Vec<u8>>,
    options: &FullDocxExportOptions,
) -> Result<(Vec<u8>, ExportReport), ExportError> {
    let nodes_by_id: HashMap<&str, &Node> = doc.nodes.iter().map(|n| (n.id.as_str(), n)).collect();

    let (main_items, detached_items): (Vec<OutlineItem>, Vec<OutlineItem>) = match &options.preset {
        DocxPreset::SelectedBranch { root_node_id } => {
            if !nodes_by_id.contains_key(root_node_id.as_str()) {
                return Err(ExportError::InvalidDocument(format!(
                    "selected branch root '{root_node_id}' not found"
                )));
            }
            (project_subtree_outline(doc, root_node_id), Vec::new())
        }
        DocxPreset::EssayOutline | DocxPreset::BulletPlan => {
            let all = project_outline(doc);
            let main = all.iter().filter(|i| !i.is_detached).cloned().collect();
            let detached = if options.include_detached {
                all.into_iter().filter(|i| i.is_detached).collect()
            } else {
                Vec::new()
            };
            (main, detached)
        }
    };

    if main_items.is_empty() {
        return Err(ExportError::InvalidDocument(
            "document has no exportable root node".to_string(),
        ));
    }

    let mut embedded_images: Vec<EmbeddedImage> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut writer = Writer::new(Vec::new());
    let map_err = |e: std::io::Error| ExportError::Xml(e.to_string());

    writer
        .write_event(Event::Decl(BytesDecl::new(
            "1.0",
            Some("UTF-8"),
            Some("yes"),
        )))
        .map_err(map_err)?;

    let mut document = BytesStart::new("w:document");
    document.push_attribute((
        "xmlns:w",
        "http://schemas.openxmlformats.org/wordprocessingml/2006/main",
    ));
    document.push_attribute((
        "xmlns:r",
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
    ));
    document.push_attribute((
        "xmlns:wp",
        "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing",
    ));
    writer
        .write_event(Event::Start(document))
        .map_err(map_err)?;
    writer
        .write_event(Event::Start(BytesStart::new("w:body")))
        .map_err(map_err)?;

    let emit_item = |writer: &mut Writer<Vec<u8>>,
                     item: &OutlineItem,
                     bullet_mode: bool,
                     embedded_images: &mut Vec<EmbeddedImage>,
                     warnings: &mut Vec<String>|
     -> Result<(), ExportError> {
        let Some(node) = nodes_by_id.get(item.node_id.as_str()) else {
            return Ok(());
        };
        let display = format_node_display_text(node, options.include_tags_and_icons);

        if item.level == 0 {
            write_styled_paragraph(writer, "Title", None, None, &display)?;
        } else if bullet_mode {
            write_styled_paragraph(
                writer,
                "ListParagraph",
                Some(item.level - 1),
                None,
                &display,
            )?;
        } else if item.level <= 3 {
            let style = format!("Heading{}", item.level);
            write_styled_paragraph(writer, &style, None, None, &display)?;
        } else {
            match options.level4_mode {
                Level4Mode::MultilevelList => {
                    write_styled_paragraph(
                        writer,
                        "ListParagraph",
                        Some(item.level - 4),
                        None,
                        &display,
                    )?;
                }
                Level4Mode::Headings => {
                    let style = format!("Heading{}", item.level.min(9));
                    write_styled_paragraph(writer, &style, None, None, &display)?;
                }
            }
        }

        if options.include_notes
            && let Some(note) = node.note.as_deref()
            && !note.trim().is_empty()
        {
            write_styled_paragraph(writer, "Normal", None, Some(360), &format!("Note: {note}"))?;
        }

        if options.include_images
            && let Some(attachments) = node.attachments.as_deref()
        {
            for att in attachments {
                if att.kind != AttachmentKind::Image {
                    continue;
                }
                if let Some(blob) = assets.get(&att.asset_path) {
                    let img_idx = embedded_images.len() + 1;
                    let (ext, content_type) = image_ext_and_mime(&att.mime_type, &att.filename);
                    let img = EmbeddedImage {
                        rel_id: format!("rId{}", img_idx + 2),
                        media_name: format!("image{img_idx}.{ext}"),
                        ext: ext.to_string(),
                        content_type: content_type.to_string(),
                        bytes: blob.clone(),
                        alt_text: att.alt_text.clone().unwrap_or_else(|| att.filename.clone()),
                        doc_pr_id: img_idx,
                    };
                    write_image_paragraph(writer, &img)?;
                    embedded_images.push(img);
                } else {
                    warnings.push(format!(
                        "Attached image could not be embedded (missing file): {}",
                        att.filename
                    ));
                }
            }
        }

        Ok(())
    };

    let bullet_mode = matches!(options.preset, DocxPreset::BulletPlan);
    for item in &main_items {
        emit_item(
            &mut writer,
            item,
            bullet_mode,
            &mut embedded_images,
            &mut warnings,
        )?;
    }

    if !detached_items.is_empty() {
        write_styled_paragraph(&mut writer, "Heading1", None, None, "Unlinked ideas")?;
        for item in &detached_items {
            let shifted = OutlineItem {
                level: item.level + 1,
                ..item.clone()
            };
            emit_item(
                &mut writer,
                &shifted,
                true,
                &mut embedded_images,
                &mut warnings,
            )?;
        }
    }

    if options.include_cross_links {
        let cross_links: Vec<(&str, &str, Option<&str>)> = doc
            .edges
            .iter()
            .filter_map(|e| match e {
                Edge::CrossLink {
                    source,
                    target,
                    label,
                    ..
                } => Some((source.as_str(), target.as_str(), label.as_deref())),
                Edge::Child { .. } => None,
            })
            .collect();

        if !cross_links.is_empty() {
            write_styled_paragraph(&mut writer, "Heading1", None, None, "Cross-links")?;
            for (src, tgt, label) in cross_links {
                let src_text = nodes_by_id.get(src).map_or(src, |n| n.text.as_str());
                let tgt_text = nodes_by_id.get(tgt).map_or(tgt, |n| n.text.as_str());
                let line = match label {
                    Some(lbl) if !lbl.trim().is_empty() => {
                        format!("{src_text} → {tgt_text}: {lbl}")
                    }
                    _ => format!("{src_text} → {tgt_text}"),
                };
                write_styled_paragraph(&mut writer, "ListParagraph", Some(0), None, &line)?;
            }
        }
    }

    writer
        .write_event(Event::End(BytesEnd::new("w:body")))
        .map_err(map_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:document")))
        .map_err(map_err)?;

    let document_xml =
        String::from_utf8(writer.into_inner()).map_err(|e| ExportError::Xml(e.to_string()))?;

    let font_override = if options.apply_map_font {
        resolve_map_font(doc)
    } else {
        None
    };

    let styles_xml = build_styles_xml(font_override)?;
    let numbering_xml = build_numbering_xml();
    let content_types_xml = build_content_types_xml(&embedded_images);
    let document_rels_xml = build_document_rels_xml(&embedded_images);

    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip_writer = ZipWriter::new(&mut cursor);
        let zip_opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        let entries: [(&str, &[u8]); 6] = [
            ("[Content_Types].xml", content_types_xml.as_bytes()),
            ("_rels/.rels", ROOT_RELS_XML.as_bytes()),
            ("word/_rels/document.xml.rels", document_rels_xml.as_bytes()),
            ("word/styles.xml", styles_xml.as_bytes()),
            ("word/numbering.xml", numbering_xml.as_bytes()),
            ("word/document.xml", document_xml.as_bytes()),
        ];

        for (name, bytes) in entries {
            zip_writer.start_file(name, zip_opts)?;
            zip_writer.write_all(bytes)?;
        }

        for img in &embedded_images {
            let media_path = format!("word/media/{}", img.media_name);
            zip_writer.start_file(&media_path, zip_opts)?;
            zip_writer.write_all(&img.bytes)?;
        }

        zip_writer.finish()?;
    }

    let exported_nodes = main_items.len() + detached_items.len();
    let summary = if warnings.is_empty() {
        format!("Exported {exported_nodes} nodes to Word (.docx) successfully.")
    } else {
        format!(
            "Exported {exported_nodes} nodes to Word (.docx) with {} warning(s).",
            warnings.len()
        )
    };

    Ok((
        cursor.into_inner(),
        ExportReport {
            exported_nodes,
            warnings,
            summary,
        },
    ))
}

pub fn export_docx_to_bytes(
    doc: &MapDocument,
    assets: &BTreeMap<String, Vec<u8>>,
    options: &FullDocxExportOptions,
) -> Result<(Vec<u8>, ExportReport), ExportError> {
    export_docx_with_assets(doc, assets, options)
}

pub fn export_docx_bytes(
    doc: &MapDocument,
    options: &DocxExportOptions,
) -> Result<Vec<u8>, ExportError> {
    let full = FullDocxExportOptions::from(options);
    let (bytes, _) = export_docx_with_assets(doc, &BTreeMap::new(), &full)?;
    Ok(bytes)
}

pub fn export_docx_to_file(
    doc: &MapDocument,
    path: &Path,
    options: &DocxExportOptions,
) -> Result<(), ExportError> {
    let bytes = export_docx_bytes(doc, options)?;
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let tmp_path = path.with_extension("docx.tmp");
    let mut file = File::create(&tmp_path)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&tmp_path, path)?;
    Ok(())
}
