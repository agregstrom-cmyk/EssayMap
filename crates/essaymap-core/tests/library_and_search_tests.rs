use std::fs;

use essaymap_core::invariants::validate_invariants;
use essaymap_core::library::{
    LibraryConfig, default_library_folder, load_library_config, save_library_config, scan_library,
};
use essaymap_core::model::{MapDocument, RichTextSpan};
use essaymap_core::ops::{add_child, disconnect_branch};
use essaymap_core::package::{SaveOptions, save_package};
use essaymap_core::rich_content::{
    add_node_link, add_node_tag, set_node_note_rich_text, set_node_rich_text,
};
use essaymap_core::search::{
    MatchField, SearchOptions, find_in_document, replace_in_document, search_library,
};
use essaymap_core::session::{CommandResult, DocumentSession, EditCommand};
use tempfile::tempdir;

#[test]
fn m6_lib_01_library_scans_default_and_custom_folders_tracks_recents_and_ignores_corrupt() {
    let dir = tempdir().unwrap();
    let default_dir = default_library_folder(&dir.path().join("Documents"));
    let custom_dir = dir.path().join("Coursework");
    fs::create_dir_all(&default_dir).unwrap();
    fs::create_dir_all(&custom_dir).unwrap();

    let essay1_path = default_dir.join("climate.essaymap");
    let essay2_path = custom_dir.join("history.essaymap");
    let corrupt_path = default_dir.join("broken.essaymap");

    save_package(
        &MapDocument::new_essay("Climate Essay"),
        &essay1_path,
        &SaveOptions::default(),
    )
    .unwrap();
    let mut essay2 = MapDocument::new_essay("History Essay");
    let root2 = essay2.root_node_id.clone();
    add_child(&mut essay2, &root2, "Primary Source").unwrap();
    save_package(&essay2, &essay2_path, &SaveOptions::default()).unwrap();
    fs::write(&corrupt_path, b"not a zip archive").unwrap();

    let mut cfg = LibraryConfig::with_default_folder(&default_dir);
    assert!(cfg.add_custom_folder(&custom_dir));
    cfg.record_recent_file(&essay1_path);
    cfg.record_recent_file(&essay2_path);
    cfg.record_recent_file(&essay1_path);

    assert_eq!(cfg.recent_files.len(), 2);
    assert_eq!(cfg.recent_files[0], essay1_path);
    assert_eq!(cfg.recent_files[1], essay2_path);

    let entries = scan_library(&cfg).unwrap();
    assert_eq!(entries.len(), 2);
    assert!(
        entries
            .iter()
            .any(|e| e.title == "Climate Essay" && e.node_count == 1)
    );
    assert!(
        entries
            .iter()
            .any(|e| e.title == "History Essay" && e.node_count == 2)
    );
}

#[test]
fn m6_lib_02_library_config_manages_custom_folders_and_persists_atomically() {
    let dir = tempdir().unwrap();
    let default_dir = default_library_folder(&dir.path().join("Documents"));
    let custom_dir = dir.path().join("UniModules");
    let config_path = dir.path().join("library.json");

    let mut cfg = LibraryConfig::with_default_folder(&default_dir);
    assert!(cfg.add_custom_folder(&custom_dir));
    assert!(!cfg.add_custom_folder(&custom_dir));
    assert!(!cfg.add_custom_folder(&default_dir));
    assert_eq!(cfg.all_folders().len(), 2);

    // Default folder cannot be removed as a custom folder.
    assert!(!cfg.remove_custom_folder(&default_dir));

    save_library_config(&cfg, &config_path).unwrap();
    assert!(!config_path.with_extension("json.tmp").exists());
    let reloaded = load_library_config(&config_path).unwrap();
    assert_eq!(reloaded, cfg);

    assert!(cfg.remove_custom_folder(&custom_dir));
    assert_eq!(cfg.all_folders().len(), 1);
}

#[test]
fn m6_src_01_find_in_document_matches_titles_notes_tags_and_links_across_detached() {
    let mut doc = MapDocument::new_essay("Renewable Energy Thesis");
    let root_id = doc.root_node_id.clone();
    let c1 = add_child(&mut doc, &root_id, "Solar Power").unwrap();
    let c2 = add_child(&mut doc, &root_id, "Unlinked Note").unwrap();
    disconnect_branch(&mut doc, &c2).unwrap();

    set_node_note_rich_text(
        &mut doc,
        &c1,
        vec![RichTextSpan {
            text: "Key solar efficiency evidence".to_string(),
            bold: None,
            italic: None,
            underline: None,
            colour: None,
            highlight: None,
            href: None,
        }],
    )
    .unwrap();
    add_node_tag(&mut doc, &c2, "SolarTag").unwrap();
    add_node_link(
        &mut doc,
        &root_id,
        "https://example.ac.uk/solar",
        Some("Solar Report".to_string()),
    )
    .unwrap();

    let matches = find_in_document(
        &doc,
        "solar",
        SearchOptions {
            case_sensitive: false,
        },
    );
    assert_eq!(matches.len(), 4);
    assert!(
        matches
            .iter()
            .any(|m| m.node_id == c1 && m.field == MatchField::Title)
    );
    assert!(
        matches
            .iter()
            .any(|m| m.node_id == c1 && m.field == MatchField::Note)
    );
    assert!(
        matches
            .iter()
            .any(|m| m.node_id == c2 && m.field == MatchField::Tag)
    );
    assert!(
        matches
            .iter()
            .any(|m| m.node_id == root_id && m.field == MatchField::Link)
    );

    let case_matches = find_in_document(
        &doc,
        "Solar",
        SearchOptions {
            case_sensitive: true,
        },
    );
    assert_eq!(case_matches.len(), 3);
}

#[test]
fn m6_src_02_replace_in_document_syncs_rich_text_preserves_invariants_and_undoes() {
    let mut doc = MapDocument::new_essay("Draft Essay");
    let root_id = doc.root_node_id.clone();
    let child_id = add_child(&mut doc, &root_id, "Draft Argument").unwrap();

    set_node_rich_text(
        &mut doc,
        &child_id,
        vec![RichTextSpan {
            text: "Draft Argument".to_string(),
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
        &child_id,
        vec![RichTextSpan {
            text: "Early draft note".to_string(),
            bold: None,
            italic: Some(true),
            underline: None,
            colour: None,
            highlight: None,
            href: None,
        }],
    )
    .unwrap();

    let mut session = DocumentSession::new(doc);

    // Single-node replace on child_id.
    let single_res = session
        .execute(EditCommand::ReplaceInDocument {
            query: "draft".to_string(),
            replacement: "Final".to_string(),
            options: SearchOptions {
                case_sensitive: false,
            },
            target_node_id: Some(child_id.clone()),
        })
        .unwrap();
    assert_eq!(single_res, CommandResult::ReplacedCount(2));

    let child = session
        .document()
        .nodes
        .iter()
        .find(|n| n.id == child_id)
        .unwrap();
    assert_eq!(child.text, "Final Argument");
    assert_eq!(child.rich_text.as_ref().unwrap()[0].text, "Final Argument");
    assert_eq!(child.note.as_deref(), Some("Early Final note"));
    assert_eq!(
        child.note_rich_text.as_ref().unwrap()[0].text,
        "Early Final note"
    );
    assert_eq!(session.document().nodes[0].text, "Draft Essay");

    // Replace All across document.
    let all_res = session
        .execute(EditCommand::ReplaceInDocument {
            query: "Draft".to_string(),
            replacement: "Polished".to_string(),
            options: SearchOptions {
                case_sensitive: true,
            },
            target_node_id: None,
        })
        .unwrap();
    assert_eq!(all_res, CommandResult::ReplacedCount(1));
    assert_eq!(session.document().nodes[0].text, "Polished Essay");
    validate_invariants(session.document()).unwrap();

    // Undo twice restores original text.
    assert!(session.undo());
    assert!(session.undo());
    assert_eq!(
        session
            .document()
            .nodes
            .iter()
            .find(|n| n.id == child_id)
            .unwrap()
            .text,
        "Draft Argument"
    );
}

#[test]
fn m6_src_03_offline_library_search_finds_matches_across_multiple_folders_with_snippets() {
    let dir = tempdir().unwrap();
    let default_dir = default_library_folder(&dir.path().join("Documents"));
    let custom_dir = dir.path().join("Term2");
    fs::create_dir_all(&default_dir).unwrap();
    fs::create_dir_all(&custom_dir).unwrap();

    let mut map_a = MapDocument::new_essay("Biology Report");
    let root_a = map_a.root_node_id.clone();
    set_node_note_rich_text(
        &mut map_a,
        &root_a,
        vec![RichTextSpan {
            text: "Photosynthesis depends on chlorophyll absorption.".to_string(),
            bold: None,
            italic: None,
            underline: None,
            colour: None,
            highlight: None,
            href: None,
        }],
    )
    .unwrap();
    let path_a = default_dir.join("biology.essaymap");
    save_package(&map_a, &path_a, &SaveOptions::default()).unwrap();

    let mut map_b = MapDocument::new_essay("Botany Notes");
    let root_b = map_b.root_node_id.clone();
    add_node_tag(&mut map_b, &root_b, "chlorophyll").unwrap();
    let path_b = custom_dir.join("botany.essaymap");
    save_package(&map_b, &path_b, &SaveOptions::default()).unwrap();

    let mut cfg = LibraryConfig::with_default_folder(&default_dir);
    cfg.add_custom_folder(&custom_dir);

    let hits = search_library(
        &cfg,
        "chlorophyll",
        SearchOptions {
            case_sensitive: false,
        },
    )
    .unwrap();
    assert_eq!(hits.len(), 2);
    assert!(
        hits.iter()
            .any(|h| h.path == path_a && h.snippet.contains("chlorophyll"))
    );
    assert!(
        hits.iter()
            .any(|h| h.path == path_b && h.field == MatchField::Tag)
    );
}

#[test]
fn m6_src_04_search_handles_empty_queries_metacharacters_and_unicode_safely() {
    let mut doc = MapDocument::new_essay("Café Economics [2024]* (£50)");
    let root_id = doc.root_node_id.clone();

    assert!(find_in_document(&doc, "", SearchOptions::default()).is_empty());
    assert!(find_in_document(&doc, "   ", SearchOptions::default()).is_empty());
    assert_eq!(
        replace_in_document(&mut doc, "", "noop", SearchOptions::default(), None),
        0
    );

    let meta_hits = find_in_document(&doc, "[2024]*", SearchOptions::default());
    assert_eq!(meta_hits.len(), 1);
    assert_eq!(meta_hits[0].node_id, root_id);

    let unicode_hits = find_in_document(
        &doc,
        "café",
        SearchOptions {
            case_sensitive: false,
        },
    );
    assert_eq!(unicode_hits.len(), 1);
}
