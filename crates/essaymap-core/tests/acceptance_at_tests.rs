use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Read};
use std::time::Instant;

use essaymap_core::export::docx::{
    DocxExportOptions, DocxPreset, FullDocxExportOptions, Level4Mode, export_docx_bytes,
    export_docx_with_assets,
};
use essaymap_core::export::markdown::{MarkdownExportOptions, export_markdown};
use essaymap_core::export::opml::{OpmlExportOptions, export_opml};
use essaymap_core::export::png::{PngExportOptions, export_png_bytes};
use essaymap_core::import::{import_indented_text, import_markdown, import_opml};
use essaymap_core::invariants::validate_invariants;
use essaymap_core::layout::{
    LayoutConfig, Rect, compute_radial_layout, move_node_position, query_visible_in_rect,
    resolve_manual_collisions, set_node_collapsed,
};
use essaymap_core::library::{LibraryConfig, default_library_folder, scan_library};
use essaymap_core::model::{AttachmentKind, LayoutMode, MapDocument, RichTextSpan};
use essaymap_core::ops::{
    add_child, add_cross_link, disconnect_branch, edit_node_text, project_outline,
    reconnect_branch, reorder_sibling,
};
use essaymap_core::package::{
    PackageLimits, SaveOptions, load_package, load_package_with_assets, save_package,
    save_package_with_assets,
};
use essaymap_core::preferences::{
    AppPreferences, DEFAULT_FALLBACK_FONT, OPEN_DYSLEXIC_FONT, ShortcutAction, ThemeMode,
    load_preferences, save_preferences,
};
use essaymap_core::rich_content::{
    AttachmentInput, RichContentError, add_node_attachment, add_node_link, add_node_tag,
    set_node_icon, set_node_note_rich_text, set_node_rich_text,
};
use essaymap_core::schema::validate_map_json_str;
use essaymap_core::search::{SearchOptions, search_library};
use essaymap_core::session::{DocumentSession, EditCommand};
use essaymap_core::storage::{
    AutosaveSession, StorageError, accept_recovery, list_pending_recoveries,
    write_recovery_snapshot,
};
use essaymap_core::versioning::{VersionStore, VersionTrigger};
use tempfile::tempdir;
use zip::ZipArchive;

fn read_docx_xml(bytes: &[u8], entry_name: &str) -> String {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).expect("valid docx zip");
    let mut entry = archive.by_name(entry_name).expect("zip entry");
    let mut out = String::new();
    entry.read_to_string(&mut out).expect("utf8 xml");
    out
}

#[test]
fn m8_at_01_essay_creation_hierarchy_and_word_2021_docx_export() {
    let mut doc = MapDocument::new_essay("Climate Adaptation Essay");
    let root = doc.root_node_id.clone();
    let sec2 = add_child(&mut doc, &root, "Economic Policy").unwrap();
    let sec1 = add_child(&mut doc, &root, "Introduction").unwrap();
    reorder_sibling(&mut doc, &sec1, 0).unwrap();

    let sub = add_child(&mut doc, &sec2, "Carbon Pricing").unwrap();
    let sub2 = add_child(&mut doc, &sub, "Border Adjustments").unwrap();
    let _deep = add_child(&mut doc, &sub2, "Sectoral Evidence").unwrap();

    validate_invariants(&doc).unwrap();
    let bytes = export_docx_bytes(&doc, &DocxExportOptions::default()).unwrap();
    let xml = read_docx_xml(&bytes, "word/document.xml");

    assert!(xml.contains(r#"w:pStyle w:val="Title""#));
    assert!(xml.contains(r#"w:pStyle w:val="Heading1""#));
    assert!(xml.contains(r#"w:pStyle w:val="Heading3""#));
    assert!(xml.contains("<w:numPr>"));
    assert!(xml.find("Introduction").unwrap() < xml.find("Economic Policy").unwrap());
}

#[test]
fn m8_at_02_synchronised_outline_projection_and_100_step_undo_redo() {
    let doc = MapDocument::new_essay("Undo Stress Essay");
    let root = doc.root_node_id.clone();
    let mut session = DocumentSession::new(doc);

    for i in 1..=120 {
        session
            .execute(EditCommand::AddChild {
                parent_id: root.clone(),
                text: format!("Idea {i}"),
            })
            .unwrap();
    }
    assert_eq!(project_outline(session.document()).len(), 121);

    for _ in 0..105 {
        assert!(session.undo());
    }
    assert_eq!(project_outline(session.document()).len(), 16);

    for _ in 0..105 {
        assert!(session.redo());
    }
    assert_eq!(project_outline(session.document()).len(), 121);
    validate_invariants(session.document()).unwrap();
}

#[test]
fn m8_at_03_detached_branches_unlinked_ideas_and_non_hierarchical_cross_links() {
    let mut doc = MapDocument::new_essay("Structured Argument");
    let root = doc.root_node_id.clone();
    let a = add_child(&mut doc, &root, "Thesis Claim").unwrap();
    let b = add_child(&mut doc, &root, "Counterclaim").unwrap();
    let detached = add_child(&mut doc, &root, "Parked Thought").unwrap();

    add_cross_link(&mut doc, &a, &b, Some("Rebuts".to_string())).unwrap();
    disconnect_branch(&mut doc, &detached).unwrap();

    // Default DOCX excludes detached; opted-in includes Unlinked ideas & Cross-links.
    let (default_docx, _) =
        export_docx_with_assets(&doc, &BTreeMap::new(), &FullDocxExportOptions::default()).unwrap();
    assert!(!read_docx_xml(&default_docx, "word/document.xml").contains("Parked Thought"));

    let (full_docx, _) = export_docx_with_assets(
        &doc,
        &BTreeMap::new(),
        &FullDocxExportOptions {
            include_detached: true,
            include_cross_links: true,
            ..Default::default()
        },
    )
    .unwrap();
    let full_xml = read_docx_xml(&full_docx, "word/document.xml");
    assert!(full_xml.contains("Unlinked ideas"));
    assert!(full_xml.contains("Parked Thought"));
    assert!(full_xml.contains("Rebuts"));

    reconnect_branch(&mut doc, &detached, &root, 2).unwrap();
    assert!(doc.detached_root_ids.is_empty());
    validate_invariants(&doc).unwrap();
}

#[test]
fn m8_at_04_radial_layout_rigid_subtree_drag_nudge_and_reapply_auto_layout() {
    let mut doc = MapDocument::new_essay("Spatial Essay");
    let root = doc.root_node_id.clone();
    let b1 = add_child(&mut doc, &root, "Branch 1").unwrap();
    let b1_child = add_child(&mut doc, &b1, "Subpoint 1A").unwrap();
    let _b2 = add_child(&mut doc, &root, "Branch 2").unwrap();

    let cfg = LayoutConfig::default();
    let before = compute_radial_layout(&doc, &cfg);
    let b1_before = before.node(&b1).unwrap().bounds;
    let c_before = before.node(&b1_child).unwrap().bounds;

    move_node_position(&mut doc, &b1, 80.0, 45.0, &cfg).unwrap();
    let after_drag = compute_radial_layout(&doc, &cfg);
    let b1_after = after_drag.node(&b1).unwrap().bounds;
    let c_after = after_drag.node(&b1_child).unwrap().bounds;
    assert!((b1_after.x - b1_before.x - 80.0).abs() < 1e-6);
    assert!((c_after.y - c_before.y - 45.0).abs() < 1e-6);

    add_child(&mut doc, &root, "New Colliding Sibling").unwrap();
    resolve_manual_collisions(&mut doc, &cfg);

    let mut session = DocumentSession::new(doc);
    session
        .execute(EditCommand::ReapplyAutomaticLayout)
        .unwrap();
    assert_eq!(
        session
            .document()
            .nodes
            .iter()
            .find(|n| n.id == b1)
            .unwrap()
            .layout_mode,
        Some(LayoutMode::Automatic)
    );
    assert!(session.undo());
    assert_eq!(
        session
            .document()
            .nodes
            .iter()
            .find(|n| n.id == b1)
            .unwrap()
            .layout_mode,
        Some(LayoutMode::Manual)
    );
}

#[test]
fn m8_at_05_rich_notes_safe_links_16_icons_tags_and_binary_attachment_round_trip() {
    let dir = tempdir().unwrap();
    let pkg_path = dir.path().join("at05.essaymap");

    let mut doc = MapDocument::new_essay("Media Essay");
    let root = doc.root_node_id.clone();

    set_node_rich_text(
        &mut doc,
        &root,
        vec![RichTextSpan {
            text: "Media Essay".to_string(),
            bold: Some(true),
            italic: None,
            underline: None,
            colour: None,
            highlight: None,
            href: None,
        }],
    )
    .unwrap();
    set_node_note_rich_text(
        &mut doc,
        &root,
        vec![RichTextSpan {
            text: "Verified study".to_string(),
            bold: None,
            italic: Some(true),
            underline: None,
            colour: None,
            highlight: None,
            href: Some("https://example.ac.uk/study".to_string()),
        }],
    )
    .unwrap();
    add_node_link(
        &mut doc,
        &root,
        "https://example.ac.uk/data",
        Some("Dataset".to_string()),
    )
    .unwrap();
    assert!(matches!(
        add_node_link(&mut doc, &root, "javascript:alert(1)", None),
        Err(RichContentError::UnsafeUrl(_))
    ));
    set_node_icon(&mut doc, &root, Some("evidence")).unwrap();
    add_node_tag(&mut doc, &root, "Peer-reviewed").unwrap();

    let png_bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 5, 6, 7, 8];
    let (att, blob) = add_node_attachment(
        &mut doc,
        &root,
        AttachmentInput {
            filename: "figure1.png".to_string(),
            mime_type: "image/png".to_string(),
            kind: AttachmentKind::Image,
            bytes: png_bytes.clone(),
            alt_text: Some("Figure 1 graph".to_string()),
        },
    )
    .unwrap();
    let mut assets = BTreeMap::new();
    assets.insert(att.asset_path.clone(), blob);

    save_package_with_assets(&doc, &assets, &pkg_path, &SaveOptions::default()).unwrap();
    let loaded = load_package_with_assets(&pkg_path, &PackageLimits::default()).unwrap();
    assert_eq!(loaded.document, doc);
    assert_eq!(loaded.assets.get(&att.asset_path), Some(&png_bytes));
    validate_map_json_str(&loaded.document.to_json_string_pretty().unwrap()).unwrap();
}

#[test]
fn m8_at_06_live_autosave_conflict_protection_crash_recovery_and_version_history() {
    let dir = tempdir().unwrap();
    let target = dir.path().join("at06.essaymap");
    let recovery_root = dir.path().join("recovery");
    let versions_root = dir.path().join("versions");

    let mut doc = MapDocument::new_essay("Autosave Essay");
    let root = doc.root_node_id.clone();
    let assets = BTreeMap::new();

    let mut autosave = AutosaveSession::new("at06_doc", &target, &recovery_root);
    autosave.save(&doc, &assets).unwrap();

    // Version store close snapshot.
    let store = VersionStore::new(&versions_root, 30);
    let v1 = store
        .record_version("at06_doc", &doc, &assets, VersionTrigger::Close, None)
        .unwrap()
        .unwrap();

    // External modification detected safely.
    let ext = MapDocument::new_essay("External Change");
    save_package(&ext, &target, &SaveOptions::default()).unwrap();
    edit_node_text(&mut doc, &root, "Local Revision").unwrap();
    assert!(matches!(
        autosave.save(&doc, &assets),
        Err(StorageError::ExternalModificationDetected { .. })
    ));

    // Crash recovery round-trip.
    write_recovery_snapshot(&recovery_root, "at06_doc", Some(&target), &doc).unwrap();
    assert_eq!(list_pending_recoveries(&recovery_root).unwrap().len(), 1);
    let recovered = accept_recovery(&recovery_root, "at06_doc").unwrap();
    assert_eq!(recovered.document.nodes[0].text, "Local Revision");

    // Version restore creates PreRestore safety snapshot.
    let restored = store
        .restore_version("at06_doc", &v1.version_id, Some((&doc, &assets)))
        .unwrap();
    assert_eq!(restored.document.nodes[0].text, "Autosave Essay");
    assert!(restored.pre_restore_snapshot.is_some());
}

#[test]
fn m8_at_07_accessible_preferences_open_dyslexic_fallback_and_shortcut_conflicts() {
    let dir = tempdir().unwrap();
    let pref_path = dir.path().join("prefs.json");

    let mut prefs = AppPreferences {
        theme: ThemeMode::HighContrast,
        text_scale_percent: 200,
        ..AppPreferences::default()
    };
    prefs.set_content_font(OPEN_DYSLEXIC_FONT);
    assert_eq!(prefs.fallback_font, DEFAULT_FALLBACK_FONT);

    assert!(
        prefs
            .shortcuts
            .rebind(ShortcutAction::SaveMap, "Ctrl+O")
            .is_err()
    );
    prefs
        .shortcuts
        .rebind(ShortcutAction::ToggleView, "Ctrl+Shift+V")
        .unwrap();

    save_preferences(&prefs, &pref_path).unwrap();
    let reloaded = load_preferences(&pref_path).unwrap();
    assert_eq!(reloaded, prefs);
}

#[test]
fn m8_at_08_map_library_folders_recents_find_replace_and_offline_search() {
    let dir = tempdir().unwrap();
    let default_dir = default_library_folder(&dir.path().join("Documents"));
    let custom_dir = dir.path().join("Research");
    fs::create_dir_all(&default_dir).unwrap();
    fs::create_dir_all(&custom_dir).unwrap();

    let mut map1 = MapDocument::new_essay("Draft Literature Review");
    let r1 = map1.root_node_id.clone();
    add_child(&mut map1, &r1, "Draft Methodology").unwrap();
    let mut session = DocumentSession::new(map1);
    session
        .execute(EditCommand::ReplaceInDocument {
            query: "Draft".to_string(),
            replacement: "Final".to_string(),
            options: SearchOptions {
                case_sensitive: true,
            },
            target_node_id: None,
        })
        .unwrap();
    assert_eq!(session.document().nodes[0].text, "Final Literature Review");

    let p1 = default_dir.join("lit_review.essaymap");
    save_package(session.document(), &p1, &SaveOptions::default()).unwrap();

    let mut cfg = LibraryConfig::with_default_folder(&default_dir);
    cfg.add_custom_folder(&custom_dir);
    cfg.record_recent_file(&p1);

    assert_eq!(scan_library(&cfg).unwrap().len(), 1);
    let hits = search_library(&cfg, "Methodology", SearchOptions::default()).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].path, p1);
}

#[test]
fn m8_at_09_full_import_export_round_trip_and_multi_root_filename_fallback() {
    // Multi-root Markdown and plain text use filename (extension stripped) as root.
    let md_doc = import_markdown(
        "# Section A\n- Point 1\n# Section B\n- Point 2\n",
        "essay_draft.md",
    )
    .unwrap();
    assert_eq!(md_doc.nodes[0].text, "essay_draft");
    let txt_doc = import_indented_text("Alpha\n  Sub\nBeta\n", "outline_notes.txt").unwrap();
    assert_eq!(txt_doc.nodes[0].text, "outline_notes");

    // OPML round-trip + Markdown export + PNG 2x transparent export.
    let (opml, _) = export_opml(&md_doc, &OpmlExportOptions::default()).unwrap();
    let opml_doc = import_opml(&opml, "roundtrip.opml").unwrap();
    assert_eq!(
        project_outline(&opml_doc).len(),
        project_outline(&md_doc).len()
    );

    let (md_out, _) = export_markdown(&md_doc, &MarkdownExportOptions::default());
    assert!(md_out.contains("Section A"));

    let (png_bytes, _) = export_png_bytes(
        &md_doc,
        &PngExportOptions {
            scale: 2,
            transparent_background: true,
        },
    )
    .unwrap();
    assert_eq!(&png_bytes[0..8], b"\x89PNG\r\n\x1a\n");

    // Collapsed node included in DOCX while excluded from PNG visual render.
    let mut c_doc = md_doc.clone();
    let sec_a_id = c_doc
        .nodes
        .iter()
        .find(|n| n.text == "Section A")
        .unwrap()
        .id
        .clone();
    set_node_collapsed(&mut c_doc, &sec_a_id, true).unwrap();
    let (_, png_report) = export_png_bytes(&c_doc, &PngExportOptions::default()).unwrap();
    let (_, docx_report) = export_docx_with_assets(
        &c_doc,
        &BTreeMap::new(),
        &FullDocxExportOptions {
            preset: DocxPreset::EssayOutline,
            level4_mode: Level4Mode::MultilevelList,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(png_report.exported_nodes < docx_report.exported_nodes);
}

#[test]
fn m8_at_10_5000_node_capacity_and_performance_budgets() {
    let dir = tempdir().unwrap();
    let pkg_5k = dir.path().join("essay_5000.essaymap");
    let pkg_500 = dir.path().join("essay_500.essaymap");
    let recovery_root = dir.path().join("recovery");

    // Build 5,000-node essay map.
    let mut doc = MapDocument::new_essay("5,000-Node Capacity Benchmark");
    let root = doc.root_node_id.clone();
    let mut l1_ids = Vec::with_capacity(50);
    for i in 0..50 {
        l1_ids.push(add_child(&mut doc, &root, format!("Chapter {i}")).unwrap());
    }
    for i in 0..4_949 {
        let parent = &l1_ids[i % l1_ids.len()];
        add_child(&mut doc, parent, format!("Evidence Point {i}")).unwrap();
    }
    assert_eq!(doc.nodes.len(), 5_000);

    // 1. Open 5,000-node .essaymap < 5 s.
    save_package(&doc, &pkg_5k, &SaveOptions::default()).unwrap();
    let t_open = Instant::now();
    let loaded = load_package(&pkg_5k).unwrap();
    assert_eq!(loaded.document.nodes.len(), 5_000);
    assert!(
        t_open.elapsed().as_secs_f64() < 5.0,
        "5k open exceeded 5 s: {:?}",
        t_open.elapsed()
    );

    // 2. 5,000-node DOCX export < 10 s.
    let t_docx = Instant::now();
    let docx_bytes = export_docx_bytes(&loaded.document, &DocxExportOptions::default()).unwrap();
    assert!(!docx_bytes.is_empty());
    assert!(
        t_docx.elapsed().as_secs_f64() < 10.0,
        "5k DOCX export exceeded 10 s: {:?}",
        t_docx.elapsed()
    );

    // 3. 5,000-node viewport culling < 33 ms (>= 30 fps frame budget).
    let layout = compute_radial_layout(&loaded.document, &LayoutConfig::default());
    let viewport = Rect {
        x: -640.0,
        y: -400.0,
        width: 1280.0,
        height: 800.0,
    };
    let t_cull = Instant::now();
    let visible = query_visible_in_rect(&loaded.document, &layout, &viewport);
    assert!(!visible.nodes.is_empty());
    assert!(
        t_cull.elapsed().as_millis() < 33,
        "5k viewport culling exceeded 33 ms: {:?}",
        t_cull.elapsed()
    );

    // 4. 1,000-node edit < 100 ms.
    let mut doc_1k = MapDocument::new_essay("1k Edit Benchmark");
    let r1k = doc_1k.root_node_id.clone();
    for i in 1..1_000 {
        add_child(&mut doc_1k, &r1k, format!("Node {i}")).unwrap();
    }
    let t_edit = Instant::now();
    add_child(&mut doc_1k, &r1k, "Interactive Edit").unwrap();
    assert!(
        t_edit.elapsed().as_millis() < 100,
        "1k edit exceeded 100 ms: {:?}",
        t_edit.elapsed()
    );

    // 5. 500-node autosave < 2 s.
    let mut doc_500 = MapDocument::new_essay("500 Autosave Benchmark");
    let r500 = doc_500.root_node_id.clone();
    for i in 1..500 {
        add_child(&mut doc_500, &r500, format!("Point {i}")).unwrap();
    }
    let mut autosave = AutosaveSession::new("bench_500", &pkg_500, &recovery_root);
    let t_save = Instant::now();
    autosave.save(&doc_500, &BTreeMap::new()).unwrap();
    assert!(
        t_save.elapsed().as_secs_f64() < 2.0,
        "500-node autosave exceeded 2 s: {:?}",
        t_save.elapsed()
    );
}
