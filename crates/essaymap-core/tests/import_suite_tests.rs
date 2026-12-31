use essaymap_core::export::opml::{OpmlExportOptions, export_opml};
use essaymap_core::import::{
    ImportError, import_indented_text, import_map_json, import_markdown, import_opml,
};
use essaymap_core::invariants::validate_invariants;
use essaymap_core::model::{MapDocument, RichTextSpan};
use essaymap_core::ops::{add_child, project_outline};
use essaymap_core::rich_content::set_node_note_rich_text;
use essaymap_core::schema::validate_map_json_str;

#[test]
fn m7_imp_01_opml_import_preserves_hierarchy_sibling_order_and_notes() {
    let mut original = MapDocument::new_essay("OPML Roundtrip");
    let root = original.root_node_id.clone();
    let a = add_child(&mut original, &root, "Alpha").unwrap();
    let _a1 = add_child(&mut original, &a, "Alpha Sub 1").unwrap();
    let _b = add_child(&mut original, &root, "Beta").unwrap();
    set_node_note_rich_text(
        &mut original,
        &a,
        vec![RichTextSpan {
            text: "Note on Alpha".to_string(),
            bold: None,
            italic: None,
            underline: None,
            colour: None,
            highlight: None,
            href: None,
        }],
    )
    .unwrap();

    let (opml, _) = export_opml(
        &original,
        &OpmlExportOptions {
            include_notes: true,
            include_detached: false,
        },
    )
    .unwrap();

    let imported = import_opml(&opml, "essay.opml").unwrap();
    validate_invariants(&imported).unwrap();
    validate_map_json_str(&imported.to_json_string_pretty().unwrap()).unwrap();

    let outline = project_outline(&imported);
    let titles: Vec<&str> = outline.iter().map(|i| i.text.as_str()).collect();
    assert_eq!(
        titles,
        vec!["OPML Roundtrip", "Alpha", "Alpha Sub 1", "Beta"]
    );
    assert_eq!(outline[0].level, 0);
    assert_eq!(outline[1].level, 1);
    assert_eq!(outline[2].level, 2);
    assert_eq!(outline[3].level, 1);

    let alpha_node = imported.nodes.iter().find(|n| n.text == "Alpha").unwrap();
    assert_eq!(alpha_node.note.as_deref(), Some("Note on Alpha"));
}

#[test]
fn m7_imp_02_markdown_import_parses_headings_and_nested_bullets_accurately() {
    let md = "\
# Renewable Energy Essay
## Introduction
- Context
  - Historical backdrop
- Thesis statement
## Arguments
### Solar Efficiency
* Cost decline
";
    let doc = import_markdown(md, "energy.md").unwrap();
    validate_invariants(&doc).unwrap();
    validate_map_json_str(&doc.to_json_string_pretty().unwrap()).unwrap();

    let outline = project_outline(&doc);
    let pairs: Vec<(usize, &str)> = outline.iter().map(|i| (i.level, i.text.as_str())).collect();
    assert_eq!(
        pairs,
        vec![
            (0, "Renewable Energy Essay"),
            (1, "Introduction"),
            (2, "Context"),
            (3, "Historical backdrop"),
            (2, "Thesis statement"),
            (1, "Arguments"),
            (2, "Solar Efficiency"),
            (3, "Cost decline"),
        ]
    );
}

#[test]
fn m7_imp_03_multi_root_markdown_and_plain_text_use_filename_as_generated_root() {
    // Multi-root Markdown -> filename (without extension) becomes primary root.
    let multi_md = "\
# Part One
- Idea A
# Part Two
- Idea B
";
    let md_doc = import_markdown(multi_md, "climate_essay.md").unwrap();
    validate_invariants(&md_doc).unwrap();
    let md_outline = project_outline(&md_doc);
    assert_eq!(md_outline[0].text, "climate_essay");
    assert_eq!(md_outline[1].level, 1);
    assert_eq!(md_outline[1].text, "Part One");
    assert_eq!(md_outline[3].level, 1);
    assert_eq!(md_outline[3].text, "Part Two");

    // Multi-root indented plain text -> filename (without extension) becomes primary root.
    let multi_txt = "\
Topic 1
  Detail 1a
Topic 2
  Detail 2a
";
    let txt_doc = import_indented_text(multi_txt, "revision_plan.txt").unwrap();
    validate_invariants(&txt_doc).unwrap();
    let txt_outline = project_outline(&txt_doc);
    assert_eq!(txt_outline[0].text, "revision_plan");
    assert_eq!(txt_outline[1].level, 1);
    assert_eq!(txt_outline[1].text, "Topic 1");
    assert_eq!(txt_outline[2].level, 2);
    assert_eq!(txt_outline[2].text, "Detail 1a");
    assert_eq!(txt_outline[3].level, 1);
    assert_eq!(txt_outline[3].text, "Topic 2");
}

#[test]
fn m7_imp_04_indented_plain_text_handles_tabs_and_spaces_across_deep_levels() {
    let tabbed =
        "Root Thesis\n\tLevel 1\n\t\tLevel 2\n\t\t\tLevel 3\n\t\t\t\tLevel 4\n\tSecond Branch\n";
    let doc = import_indented_text(tabbed, "deep.txt").unwrap();
    validate_invariants(&doc).unwrap();
    validate_map_json_str(&doc.to_json_string_pretty().unwrap()).unwrap();

    let outline = project_outline(&doc);
    let levels: Vec<(usize, &str)> = outline.iter().map(|i| (i.level, i.text.as_str())).collect();
    assert_eq!(
        levels,
        vec![
            (0, "Root Thesis"),
            (1, "Level 1"),
            (2, "Level 2"),
            (3, "Level 3"),
            (4, "Level 4"),
            (1, "Second Branch"),
        ]
    );
}

#[test]
fn m7_imp_05_map_json_import_rejects_malformed_or_cyclic_documents_with_diagnostics() {
    // Malformed JSON
    assert!(matches!(
        import_map_json("{ not valid json"),
        Err(ImportError::Schema(_))
    ));

    // Cyclic child edge fails PRD §7.4 invariants
    let cyclic = r#"{
      "format": "essaymap",
      "version": 1,
      "rootNodeId": "n_root",
      "detachedRootIds": [],
      "nodes": [
        { "id": "n_root", "text": "Root" },
        { "id": "n_a", "text": "A" },
        { "id": "n_b", "text": "B" }
      ],
      "edges": [
        { "id": "e1", "type": "child", "source": "n_root", "target": "n_a", "order": 0 },
        { "id": "e2", "type": "child", "source": "n_a", "target": "n_b", "order": 0 },
        { "id": "e3", "type": "child", "source": "n_b", "target": "n_a", "order": 0 }
      ]
    }"#;
    assert!(matches!(
        import_map_json(cyclic),
        Err(ImportError::Invariants(_))
    ));
}

#[test]
fn m7_imp_06_malformed_opml_and_empty_inputs_return_safe_errors() {
    assert!(matches!(
        import_opml("<opml><body><outline text=\"Unclosed\"></body>", "bad.opml"),
        Err(ImportError::Xml(_))
    ));
    assert!(matches!(
        import_markdown("   \n  \n", "empty.md"),
        Err(ImportError::EmptyInput)
    ));
    assert!(matches!(
        import_indented_text("\t  \n", "empty.txt"),
        Err(ImportError::EmptyInput)
    ));
}
