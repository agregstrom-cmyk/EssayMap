//! Word 2021+ / Microsoft 365 OOXML DOCX exporter.

use std::collections::BTreeMap;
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
use crate::model::MapDocument;
use crate::ops::{OutlineItem, project_outline};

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

const CONTENT_TYPES_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
  <Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
  <Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/>
</Types>"#;

const ROOT_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

const DOCUMENT_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering" Target="numbering.xml"/>
</Relationships>"#;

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

fn build_document_xml(
    items: &[OutlineItem],
    options: &DocxExportOptions,
) -> Result<String, ExportError> {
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
    writer
        .write_event(Event::Start(document))
        .map_err(map_err)?;
    writer
        .write_event(Event::Start(BytesStart::new("w:body")))
        .map_err(map_err)?;

    for item in items {
        writer
            .write_event(Event::Start(BytesStart::new("w:p")))
            .map_err(map_err)?;
        writer
            .write_event(Event::Start(BytesStart::new("w:pPr")))
            .map_err(map_err)?;

        match item.level {
            0 => {
                let mut ps = BytesStart::new("w:pStyle");
                ps.push_attribute(("w:val", "Title"));
                writer.write_event(Event::Empty(ps)).map_err(map_err)?;
            }
            1..=3 => {
                let style_name = format!("Heading{}", item.level);
                let mut ps = BytesStart::new("w:pStyle");
                ps.push_attribute(("w:val", style_name.as_str()));
                writer.write_event(Event::Empty(ps)).map_err(map_err)?;
            }
            lvl => match options.level4_mode {
                Level4Mode::MultilevelList => {
                    let mut ps = BytesStart::new("w:pStyle");
                    ps.push_attribute(("w:val", "ListParagraph"));
                    writer.write_event(Event::Empty(ps)).map_err(map_err)?;

                    writer
                        .write_event(Event::Start(BytesStart::new("w:numPr")))
                        .map_err(map_err)?;
                    let ilvl_str = (lvl - 4).min(8).to_string();
                    let mut ilvl = BytesStart::new("w:ilvl");
                    ilvl.push_attribute(("w:val", ilvl_str.as_str()));
                    writer.write_event(Event::Empty(ilvl)).map_err(map_err)?;

                    let mut num_id = BytesStart::new("w:numId");
                    num_id.push_attribute(("w:val", "1"));
                    writer.write_event(Event::Empty(num_id)).map_err(map_err)?;
                    writer
                        .write_event(Event::End(BytesEnd::new("w:numPr")))
                        .map_err(map_err)?;
                }
                Level4Mode::Headings => {
                    let style_name = format!("Heading{}", lvl.min(9));
                    let mut ps = BytesStart::new("w:pStyle");
                    ps.push_attribute(("w:val", style_name.as_str()));
                    writer.write_event(Event::Empty(ps)).map_err(map_err)?;
                }
            },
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
            .write_event(Event::Text(BytesText::new(&item.text)))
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
    }

    writer
        .write_event(Event::End(BytesEnd::new("w:body")))
        .map_err(map_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:document")))
        .map_err(map_err)?;

    String::from_utf8(writer.into_inner()).map_err(|e| ExportError::Xml(e.to_string()))
}

pub fn export_docx_bytes(
    doc: &MapDocument,
    options: &DocxExportOptions,
) -> Result<Vec<u8>, ExportError> {
    let items: Vec<OutlineItem> = project_outline(doc)
        .into_iter()
        .filter(|item| !item.is_detached)
        .collect();
    if items.is_empty() {
        return Err(ExportError::InvalidDocument(
            "document has no exportable root node".to_string(),
        ));
    }

    let font_override = if options.apply_map_font {
        resolve_map_font(doc)
    } else {
        None
    };

    let document_xml = build_document_xml(&items, options)?;
    let styles_xml = build_styles_xml(font_override)?;
    let numbering_xml = build_numbering_xml();

    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut cursor);
        let zip_opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        let entries: [(&str, &[u8]); 6] = [
            ("[Content_Types].xml", CONTENT_TYPES_XML.as_bytes()),
            ("_rels/.rels", ROOT_RELS_XML.as_bytes()),
            ("word/_rels/document.xml.rels", DOCUMENT_RELS_XML.as_bytes()),
            ("word/styles.xml", styles_xml.as_bytes()),
            ("word/numbering.xml", numbering_xml.as_bytes()),
            ("word/document.xml", document_xml.as_bytes()),
        ];

        for (name, bytes) in entries {
            writer.start_file(name, zip_opts)?;
            writer.write_all(bytes)?;
        }

        writer.finish()?;
    }

    Ok(cursor.into_inner())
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

pub fn export_docx_with_assets(
    _doc: &MapDocument,
    _assets: &BTreeMap<String, Vec<u8>>,
    _options: &FullDocxExportOptions,
) -> Result<(Vec<u8>, ExportReport), ExportError> {
    todo!("M7 TDD: implement export_docx_with_assets after Red-phase verification")
}
