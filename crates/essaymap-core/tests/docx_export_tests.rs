use std::io::{Cursor, Read};

use essaymap_core::export::docx::{DocxExportOptions, Level4Mode, export_docx_bytes};
use essaymap_core::model::{MapDocument, NodeStyle, ViewState};
use essaymap_core::ops::add_child;
use quick_xml::Reader;
use quick_xml::events::Event;
use zip::ZipArchive;

fn read_zip_text(bytes: &[u8], entry_name: &str) -> String {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).expect("valid docx zip");
    let mut entry = archive
        .by_name(entry_name)
        .unwrap_or_else(|_| panic!("missing DOCX entry '{entry_name}'"));
    let mut out = String::new();
    entry.read_to_string(&mut out).expect("read utf8 xml");
    out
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

fn build_deep_essay(depth: usize) -> MapDocument {
    let mut doc = MapDocument::new_essay("Essay Root");
    let mut parent = doc.root_node_id.clone();
    for lvl in 1..=depth {
        parent = add_child(&mut doc, &parent, format!("Level {lvl} Node")).expect("add child");
    }
    doc
}

#[test]
fn m1_docx_01_export_docx_produces_valid_ooxml_zip_package() {
    let doc = build_deep_essay(3);
    let bytes = export_docx_bytes(&doc, &DocxExportOptions::default()).expect("export docx");

    let required_entries = [
        "[Content_Types].xml",
        "_rels/.rels",
        "word/document.xml",
        "word/styles.xml",
        "word/numbering.xml",
        "word/_rels/document.xml.rels",
    ];

    for entry in required_entries {
        let xml = read_zip_text(&bytes, entry);
        assert_well_formed_xml(&xml, entry);
    }
}

#[test]
fn m1_docx_02_export_docx_maps_root_and_levels_1_to_3_to_genuine_word_styles() {
    let doc = build_deep_essay(3);
    let bytes = export_docx_bytes(&doc, &DocxExportOptions::default()).expect("export docx");
    let xml = read_zip_text(&bytes, "word/document.xml");

    assert!(
        xml.contains(r#"w:pStyle w:val="Title""#),
        "root must use Title style"
    );
    assert!(
        xml.contains(r#"w:pStyle w:val="Heading1""#),
        "level 1 must use Heading1"
    );
    assert!(
        xml.contains(r#"w:pStyle w:val="Heading2""#),
        "level 2 must use Heading2"
    );
    assert!(
        xml.contains(r#"w:pStyle w:val="Heading3""#),
        "level 3 must use Heading3"
    );

    // Verify exact order and no simulated spacing/tabs before headings.
    let pos_root = xml.find("Essay Root").expect("root text");
    let pos_l1 = xml.find("Level 1 Node").expect("l1 text");
    let pos_l2 = xml.find("Level 2 Node").expect("l2 text");
    let pos_l3 = xml.find("Level 3 Node").expect("l3 text");
    assert!(pos_root < pos_l1 && pos_l1 < pos_l2 && pos_l2 < pos_l3);
    assert!(
        !xml.contains("<w:tab/>"),
        "must not simulate hierarchy with tabs"
    );
    assert!(
        !xml.contains(">  Level"),
        "must not simulate hierarchy with leading spaces"
    );
}

#[test]
fn m1_docx_03_export_docx_maps_level_4_plus_to_multilevel_list_by_default() {
    let doc = build_deep_essay(6);
    let bytes = export_docx_bytes(&doc, &DocxExportOptions::default()).expect("export docx");
    let xml = read_zip_text(&bytes, "word/document.xml");

    assert!(
        xml.contains("<w:numPr>"),
        "level 4+ default must use genuine OOXML numPr"
    );
    assert!(
        xml.contains(r#"w:ilvl w:val="0""#),
        "level 4 should map to list ilvl 0"
    );
    assert!(
        xml.contains(r#"w:ilvl w:val="1""#),
        "level 5 should map to list ilvl 1"
    );
    assert!(
        xml.contains(r#"w:ilvl w:val="2""#),
        "level 6 should map to list ilvl 2"
    );
    assert!(!xml.contains(r#"w:pStyle w:val="Heading4""#));
}

#[test]
fn m1_docx_04_export_docx_supports_heading_4_onward_option() {
    let doc = build_deep_essay(6);
    let opts = DocxExportOptions {
        level4_mode: Level4Mode::Headings,
        apply_map_font: false,
    };
    let bytes = export_docx_bytes(&doc, &opts).expect("export docx");
    let xml = read_zip_text(&bytes, "word/document.xml");

    assert!(xml.contains(r#"w:pStyle w:val="Heading4""#));
    assert!(xml.contains(r#"w:pStyle w:val="Heading5""#));
    assert!(xml.contains(r#"w:pStyle w:val="Heading6""#));
}

#[test]
fn m1_docx_05_export_docx_inherits_word_template_fonts_by_default_and_applies_map_font_when_opted_in()
 {
    let mut doc = build_deep_essay(1);
    doc.nodes[0].style = Some(NodeStyle {
        font_family: Some("OpenDyslexic".to_string()),
        ..Default::default()
    });

    let default_bytes =
        export_docx_bytes(&doc, &DocxExportOptions::default()).expect("default export");
    let default_doc_xml = read_zip_text(&default_bytes, "word/document.xml");
    let default_styles_xml = read_zip_text(&default_bytes, "word/styles.xml");
    assert!(
        !default_doc_xml.contains("OpenDyslexic") && !default_styles_xml.contains("OpenDyslexic"),
        "default export must inherit Word template fonts without forcing OpenDyslexic"
    );

    let font_opts = DocxExportOptions {
        level4_mode: Level4Mode::MultilevelList,
        apply_map_font: true,
    };
    let font_bytes = export_docx_bytes(&doc, &font_opts).expect("font export");
    let font_doc_xml = read_zip_text(&font_bytes, "word/document.xml");
    let font_styles_xml = read_zip_text(&font_bytes, "word/styles.xml");
    assert!(
        font_doc_xml.contains("OpenDyslexic") || font_styles_xml.contains("OpenDyslexic"),
        "opt-in apply_map_font must write OpenDyslexic into w:rFonts"
    );
}

#[test]
fn m1_docx_06_export_docx_includes_collapsed_descendants() {
    let mut doc = MapDocument::new_essay("Thesis");
    let root = doc.root_node_id.clone();
    let arg = add_child(&mut doc, &root, "Collapsed Section").expect("arg");
    let _ev = add_child(&mut doc, &arg, "Hidden Evidence Inside Collapsed Section").expect("ev");
    doc.view = Some(ViewState {
        zoom: Some(1.0),
        viewport: None,
        collapsed_node_ids: Some(vec![arg]),
        extra: Default::default(),
    });

    let bytes = export_docx_bytes(&doc, &DocxExportOptions::default()).expect("export docx");
    let xml = read_zip_text(&bytes, "word/document.xml");
    assert!(
        xml.contains("Hidden Evidence Inside Collapsed Section"),
        "collapsed descendants must remain included in structured DOCX export"
    );
}

#[test]
fn m1_docx_07_export_docx_escapes_xml_special_characters_safely() {
    let mut doc = MapDocument::new_essay(r#"A & B < "C" > 'D'"#);
    let root = doc.root_node_id.clone();
    add_child(&mut doc, &root, "Cost < £5 & > £1").expect("child");

    let bytes = export_docx_bytes(&doc, &DocxExportOptions::default()).expect("export docx");
    let xml = read_zip_text(&bytes, "word/document.xml");
    assert_well_formed_xml(&xml, "word/document.xml");

    // Extract decoded text content from <w:t> elements via quick-xml to verify exact unescaped round-trip.
    let mut reader = Reader::from_str(&xml);
    let mut buf = Vec::new();
    let mut in_text = false;
    let mut extracted = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) if e.name().as_ref() == b"w:t" => in_text = true,
            Ok(Event::End(e)) if e.name().as_ref() == b"w:t" => in_text = false,
            Ok(Event::Text(t)) if in_text => {
                extracted.push(t.unescape().expect("unescape").into_owned());
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(err) => panic!("XML parse error: {err}"),
        }
        buf.clear();
    }

    assert!(extracted.iter().any(|s| s == r#"A & B < "C" > 'D'"#));
    assert!(extracted.iter().any(|s| s == "Cost < £5 & > £1"));
}
