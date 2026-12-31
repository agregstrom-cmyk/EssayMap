use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use essaymap_core::export::docx::{
    DocxPreset, FullDocxExportOptions, Level4Mode, export_docx_with_assets,
};
use essaymap_core::export::markdown::{MarkdownExportOptions, MarkdownPreset, export_markdown};
use essaymap_core::export::opml::{OpmlExportOptions, export_opml};
use essaymap_core::export::png::{PngExportOptions, export_png_bytes};
use essaymap_core::import::import_map_json;
use essaymap_core::layout::set_node_collapsed;
use essaymap_core::model::{
    AttachmentKind, MapDocument, NodeShape, NodeStyle, RichTextSpan, ViewState,
};
use essaymap_core::ops::{add_child, add_cross_link, disconnect_branch};
use essaymap_core::package::{
    PackageLimits, SaveOptions, load_package_with_assets, save_package_with_assets,
};
use essaymap_core::rich_content::{
    AttachmentInput, add_node_attachment, add_node_tag, set_node_icon, set_node_note_rich_text,
    set_node_style,
};
use quick_xml::Reader;
use quick_xml::events::Event;
use serde_json::Value;
use tempfile::tempdir;
use zip::ZipArchive;

fn read_zip_text(bytes: &[u8], entry_name: &str) -> String {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).expect("valid docx zip");
    let mut entry = archive
        .by_name(entry_name)
        .unwrap_or_else(|_| panic!("missing zip entry '{entry_name}'"));
    let mut out = String::new();
    entry.read_to_string(&mut out).expect("utf8 text");
    out
}

fn zip_has_entry(bytes: &[u8], entry_name: &str) -> bool {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).expect("valid zip");
    archive.by_name(entry_name).is_ok()
}

fn assert_well_formed_xml(xml: &str, label: &str) {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(err) => panic!("XML '{label}' is malformed: {err}"),
        }
        buf.clear();
    }
}

fn make_minimal_png() -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, 2, 2);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&[
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
            ])
            .unwrap();
    }
    out
}

#[test]
fn m7_docx_01_bullet_plan_and_selected_branch_presets_preserve_order_and_collapsed_nodes() {
    let mut doc = MapDocument::new_essay("Global Trade Essay");
    let root = doc.root_node_id.clone();
    let _b1 = add_child(&mut doc, &root, "Introduction").unwrap();
    let b2 = add_child(&mut doc, &root, "Economic Impacts").unwrap();
    let b2_1 = add_child(&mut doc, &b2, "Supply Chains").unwrap();
    let _b2_2 = add_child(&mut doc, &b2_1, "Hidden Collapsed Detail").unwrap();
    set_node_collapsed(&mut doc, &b2_1, true).unwrap();

    // 1. BulletPlan preset: root is Title, children are genuine OOXML ListParagraph + numPr.
    let bullet_opts = FullDocxExportOptions {
        preset: DocxPreset::BulletPlan,
        ..Default::default()
    };
    let (bullet_bytes, bullet_report) =
        export_docx_with_assets(&doc, &BTreeMap::new(), &bullet_opts).unwrap();
    let bullet_xml = read_zip_text(&bullet_bytes, "word/document.xml");
    assert_well_formed_xml(&bullet_xml, "bullet document.xml");
    assert!(bullet_xml.contains(r#"w:pStyle w:val="Title""#));
    assert!(bullet_xml.contains(r#"w:pStyle w:val="ListParagraph""#));
    assert!(!bullet_xml.contains(r#"w:pStyle w:val="Heading1""#));
    assert!(bullet_xml.contains("Hidden Collapsed Detail"));
    assert_eq!(bullet_report.exported_nodes, 5);

    // 2. SelectedBranch preset: rebases b2 ("Economic Impacts") as Title and excludes b1.
    let branch_opts = FullDocxExportOptions {
        preset: DocxPreset::SelectedBranch {
            root_node_id: b2.clone(),
        },
        ..Default::default()
    };
    let (branch_bytes, branch_report) =
        export_docx_with_assets(&doc, &BTreeMap::new(), &branch_opts).unwrap();
    let branch_xml = read_zip_text(&branch_bytes, "word/document.xml");
    assert!(branch_xml.contains("Economic Impacts"));
    assert!(branch_xml.contains("Supply Chains"));
    assert!(branch_xml.contains("Hidden Collapsed Detail"));
    assert!(!branch_xml.contains("Introduction"));
    assert!(!branch_xml.contains("Global Trade Essay"));
    assert_eq!(branch_report.exported_nodes, 3);
    assert!(branch_xml.contains(r#"w:pStyle w:val="Title""#));
    assert!(branch_xml.contains(r#"w:pStyle w:val="Heading1""#));
    assert!(branch_xml.contains(r#"w:pStyle w:val="Heading2""#));
}

#[test]
fn m7_docx_02_options_control_notes_detached_cross_links_and_tags_icons() {
    let mut doc = MapDocument::new_essay("Ethics Essay");
    let root = doc.root_node_id.clone();
    let c1 = add_child(&mut doc, &root, "Utilitarianism").unwrap();
    let c2 = add_child(&mut doc, &root, "Deontology").unwrap();
    let det = add_child(&mut doc, &root, "Floating Thought").unwrap();
    disconnect_branch(&mut doc, &det).unwrap();

    set_node_note_rich_text(
        &mut doc,
        &c1,
        vec![RichTextSpan {
            text: "Cite Mill (1863)".to_string(),
            bold: None,
            italic: None,
            underline: None,
            colour: None,
            highlight: None,
            href: None,
        }],
    )
    .unwrap();
    set_node_icon(&mut doc, &c1, Some("evidence")).unwrap();
    add_node_tag(&mut doc, &c1, "Core theory").unwrap();
    add_cross_link(&mut doc, &c1, &c2, Some("Contrasts with".to_string())).unwrap();

    // Default options exclude notes, detached, cross-links, and tags/icons.
    let (default_bytes, _) =
        export_docx_with_assets(&doc, &BTreeMap::new(), &FullDocxExportOptions::default()).unwrap();
    let default_xml = read_zip_text(&default_bytes, "word/document.xml");
    assert!(!default_xml.contains("Cite Mill (1863)"));
    assert!(!default_xml.contains("Floating Thought"));
    assert!(!default_xml.contains("Contrasts with"));
    assert!(!default_xml.contains("Core theory"));

    // All optional sections enabled.
    let all_opts = FullDocxExportOptions {
        preset: DocxPreset::EssayOutline,
        level4_mode: Level4Mode::MultilevelList,
        apply_map_font: false,
        include_notes: true,
        include_images: false,
        include_cross_links: true,
        include_detached: true,
        include_tags_and_icons: true,
    };
    let (full_bytes, _) = export_docx_with_assets(&doc, &BTreeMap::new(), &all_opts).unwrap();
    let full_xml = read_zip_text(&full_bytes, "word/document.xml");
    assert_well_formed_xml(&full_xml, "full document.xml");
    assert!(full_xml.contains("Cite Mill (1863)"));
    assert!(full_xml.contains("Unlinked ideas"));
    assert!(full_xml.contains("Floating Thought"));
    assert!(full_xml.contains("Cross-links"));
    assert!(full_xml.contains("Contrasts with"));
    assert!(full_xml.contains("Evidence / Data"));
    assert!(full_xml.contains("Core theory"));
}

#[test]
fn m7_docx_03_embeds_images_into_word_media_and_reports_missing_blob_warning() {
    let mut doc = MapDocument::new_essay("Illustrated Report");
    let root = doc.root_node_id.clone();

    let png_bytes = make_minimal_png();
    let (att_present, blob) = add_node_attachment(
        &mut doc,
        &root,
        AttachmentInput {
            filename: "chart.png".to_string(),
            mime_type: "image/png".to_string(),
            kind: AttachmentKind::Image,
            bytes: png_bytes,
            alt_text: Some("Sales chart".to_string()),
        },
    )
    .unwrap();
    let (_att_missing, _) = add_node_attachment(
        &mut doc,
        &root,
        AttachmentInput {
            filename: "missing.png".to_string(),
            mime_type: "image/png".to_string(),
            kind: AttachmentKind::Image,
            bytes: vec![1, 2, 3],
            alt_text: None,
        },
    )
    .unwrap();

    // Provide only the first blob in assets map; second is intentionally absent.
    let mut assets = BTreeMap::new();
    assets.insert(att_present.asset_path.clone(), blob);

    let opts = FullDocxExportOptions {
        include_images: true,
        ..Default::default()
    };
    let (docx_bytes, report) = export_docx_with_assets(&doc, &assets, &opts).unwrap();

    assert!(zip_has_entry(&docx_bytes, "word/media/image1.png"));
    let rels_xml = read_zip_text(&docx_bytes, "word/_rels/document.xml.rels");
    assert!(rels_xml.contains("media/image1.png"));
    let ct_xml = read_zip_text(&docx_bytes, "[Content_Types].xml");
    assert!(ct_xml.contains("image/png"));
    let doc_xml = read_zip_text(&docx_bytes, "word/document.xml");
    assert_well_formed_xml(&doc_xml, "image document.xml");
    assert!(doc_xml.contains("<w:drawing>"));
    assert!(doc_xml.contains("Sales chart"));

    assert_eq!(report.warnings.len(), 1);
    assert!(report.warnings[0].contains("missing.png"));
}

#[test]
fn m7_md_01_markdown_export_preserves_hierarchy_escaping_options_and_collapsed_nodes() {
    let mut doc = MapDocument::new_essay("Essay *Title* [v1]");
    let root = doc.root_node_id.clone();
    let c1 = add_child(&mut doc, &root, "Section #1 _Intro_").unwrap();
    let _c2 = add_child(&mut doc, &c1, "Collapsed Subpoint").unwrap();
    let det = add_child(&mut doc, &root, "Detached Idea").unwrap();
    disconnect_branch(&mut doc, &det).unwrap();
    set_node_collapsed(&mut doc, &c1, true).unwrap();
    set_node_note_rich_text(
        &mut doc,
        &c1,
        vec![RichTextSpan {
            text: "Key reference note".to_string(),
            bold: None,
            italic: None,
            underline: None,
            colour: None,
            highlight: None,
            href: None,
        }],
    )
    .unwrap();

    let opts = MarkdownExportOptions {
        preset: MarkdownPreset::HeadingsAndBullets,
        include_notes: true,
        include_cross_links: false,
        include_detached: true,
        include_tags_and_icons: false,
    };
    let (md, report) = export_markdown(&doc, &opts);

    assert!(md.starts_with("# Essay \\*Title\\* \\[v1\\]"));
    assert!(md.contains("## Section \\#1 \\_Intro\\_"));
    assert!(md.contains("Key reference note"));
    assert!(md.contains("Collapsed Subpoint"));
    assert!(md.contains("## Unlinked ideas"));
    assert!(md.contains("Detached Idea"));
    assert_eq!(report.exported_nodes, 4);
}

#[test]
fn m7_opml_01_opml_export_produces_valid_xml_with_notes_and_exact_order() {
    let mut doc = MapDocument::new_essay("OPML Essay");
    let root = doc.root_node_id.clone();
    let c1 = add_child(&mut doc, &root, "First Point").unwrap();
    let _c2 = add_child(&mut doc, &root, "Second Point").unwrap();
    set_node_note_rich_text(
        &mut doc,
        &c1,
        vec![RichTextSpan {
            text: "Supporting quote & source".to_string(),
            bold: None,
            italic: None,
            underline: None,
            colour: None,
            highlight: None,
            href: None,
        }],
    )
    .unwrap();

    let opts = OpmlExportOptions {
        include_notes: true,
        include_detached: false,
    };
    let (opml, report) = export_opml(&doc, &opts).unwrap();
    assert_well_formed_xml(&opml, "exported opml");
    assert!(opml.contains(r#"version="2.0""#));
    assert!(opml.contains("Supporting quote &amp; source"));
    let p1 = opml.find("First Point").unwrap();
    let p2 = opml.find("Second Point").unwrap();
    assert!(p1 < p2);
    assert_eq!(report.exported_nodes, 3);
}

#[test]
fn m7_png_01_png_export_scales_1x_2x_3x_respects_transparency_and_collapse_state() {
    let mut doc = MapDocument::new_essay("Visual Map");
    let root = doc.root_node_id.clone();
    let c1 = add_child(&mut doc, &root, "Visible Branch").unwrap();
    let _hidden = add_child(&mut doc, &c1, "Hidden Child").unwrap();
    set_node_collapsed(&mut doc, &c1, true).unwrap();

    let (png_1x, report_1x) = export_png_bytes(
        &doc,
        &PngExportOptions {
            scale: 1,
            transparent_background: false,
        },
    )
    .unwrap();
    let (png_2x_trans, report_2x) = export_png_bytes(
        &doc,
        &PngExportOptions {
            scale: 2,
            transparent_background: true,
        },
    )
    .unwrap();

    // Valid PNG magic signature.
    assert_eq!(&png_1x[0..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(&png_2x_trans[0..8], b"\x89PNG\r\n\x1a\n");

    // Collapsed child excluded from PNG visual export -> 2 visible nodes.
    assert_eq!(report_1x.exported_nodes, 2);
    assert_eq!(report_2x.exported_nodes, 2);

    // Decode both PNGs to verify exact 2x dimensions and corner background alpha.
    let dec1 = png::Decoder::new(Cursor::new(&png_1x));
    let mut reader1 = dec1.read_info().unwrap();
    let mut buf1 = vec![0u8; reader1.output_buffer_size()];
    let info1 = reader1.next_frame(&mut buf1).unwrap();

    let dec2 = png::Decoder::new(Cursor::new(&png_2x_trans));
    let mut reader2 = dec2.read_info().unwrap();
    let mut buf2 = vec![0u8; reader2.output_buffer_size()];
    let info2 = reader2.next_frame(&mut buf2).unwrap();

    assert_eq!(info2.width, info1.width * 2);
    assert_eq!(info2.height, info1.height * 2);
    // Corner pixel (0, 0) RGBA alpha: 255 for opaque, 0 for transparent.
    assert_eq!(buf1[3], 255);
    assert_eq!(buf2[3], 0);
}

#[test]
fn m7_exp_01_export_report_summarises_exported_counts_and_partial_failures() {
    let doc = MapDocument::new_essay("Summary Test");
    let (_, clean_report) =
        export_docx_with_assets(&doc, &BTreeMap::new(), &FullDocxExportOptions::default()).unwrap();
    assert_eq!(clean_report.exported_nodes, 1);
    assert!(clean_report.warnings.is_empty());
    assert!(!clean_report.summary.trim().is_empty());
}

#[test]
fn m7_exp_02_map_json_and_essaymap_round_trip_preserves_rich_content_and_unknown_fields() {
    let dir = tempdir().unwrap();
    let pkg_path = dir.path().join("roundtrip.essaymap");

    let mut doc = MapDocument::new_essay("Rich Round-Trip");
    doc.extra.insert(
        "futureExtension".to_string(),
        Value::String("kept".to_string()),
    );
    let root = doc.root_node_id.clone();
    let c1 = add_child(&mut doc, &root, "Styled Child").unwrap();
    set_node_icon(&mut doc, &c1, Some("thesis")).unwrap();
    add_node_tag(&mut doc, &c1, "Important").unwrap();
    set_node_style(
        &mut doc,
        &c1,
        NodeStyle {
            shape: Some(NodeShape::Pill),
            font_size: Some(18.0),
            ..Default::default()
        },
    )
    .unwrap();
    doc.view = Some(ViewState {
        zoom: Some(1.25),
        viewport: None,
        collapsed_node_ids: Some(vec![c1]),
        extra: Default::default(),
    });

    // map.json round-trip
    let json = doc.to_json_string_pretty().unwrap();
    let from_json = import_map_json(&json).unwrap();
    assert_eq!(from_json, doc);

    // .essaymap round-trip
    save_package_with_assets(&doc, &BTreeMap::new(), &pkg_path, &SaveOptions::default()).unwrap();
    let from_pkg = load_package_with_assets(&pkg_path, &PackageLimits::default()).unwrap();
    assert_eq!(from_pkg.document, doc);
}
