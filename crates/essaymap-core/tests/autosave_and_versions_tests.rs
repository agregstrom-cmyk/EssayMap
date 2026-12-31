use std::collections::BTreeMap;
use std::fs;
use std::time::Instant;

use essaymap_core::model::{AttachmentKind, MapDocument};
use essaymap_core::ops::{add_child, edit_node_text};
use essaymap_core::package::{PackageLimits, SaveOptions, load_package_with_assets, save_package};
use essaymap_core::rich_content::{AttachmentInput, add_node_attachment};
use essaymap_core::storage::{
    AutosaveSession, StorageError, accept_recovery, discard_recovery, list_pending_recoveries,
    write_recovery_snapshot,
};
use essaymap_core::versioning::{VersionStore, VersionTrigger};
use tempfile::tempdir;

#[test]
fn m6_save_01_atomic_autosave_writes_backup_cleans_tmp_and_meets_500_node_budget() {
    let dir = tempdir().unwrap();
    let target = dir.path().join("essay_500.essaymap");
    let recovery_root = dir.path().join("recovery");

    let mut doc = MapDocument::new_essay("500-Node Essay");
    let root_id = doc.root_node_id.clone();
    for i in 1..500 {
        let parent = if i <= 25 {
            root_id.clone()
        } else {
            doc.nodes[1 + (i % 25)].id.clone()
        };
        add_child(&mut doc, &parent, format!("Essay Point {i}")).unwrap();
    }
    assert_eq!(doc.nodes.len(), 500);

    let mut autosave = AutosaveSession::new("doc_500", &target, &recovery_root);
    let assets = BTreeMap::new();

    let start = Instant::now();
    autosave.save(&doc, &assets).unwrap();
    let elapsed = start.elapsed();
    assert!(
        elapsed.as_secs_f64() < 2.0,
        "500-node autosave must complete under 2 s, took {elapsed:?}"
    );
    assert!(!target.with_extension("essaymap.tmp").exists());

    // Edit root and save a second time -> backup must hold the FIRST saved document.
    let first_doc = doc.clone();
    edit_node_text(&mut doc, &root_id, "500-Node Essay Revised").unwrap();
    autosave.save(&doc, &assets).unwrap();

    let reloaded = load_package_with_assets(&target, &PackageLimits::default()).unwrap();
    assert_eq!(reloaded.document, doc);

    let backup_path = autosave.backup_path();
    assert!(backup_path.exists());
    let backup_loaded = load_package_with_assets(&backup_path, &PackageLimits::default()).unwrap();
    assert_eq!(backup_loaded.document, first_doc);
}

#[test]
fn m6_save_02_detects_external_modification_and_supports_overwrite_or_save_as_copy() {
    let dir = tempdir().unwrap();
    let target = dir.path().join("shared.essaymap");
    let copy_path = dir.path().join("shared_copy.essaymap");
    let recovery_root = dir.path().join("recovery");

    let mut doc = MapDocument::new_essay("Original Essay");
    let root_id = doc.root_node_id.clone();
    let assets = BTreeMap::new();

    let mut autosave = AutosaveSession::new("doc_shared", &target, &recovery_root);
    autosave.save(&doc, &assets).unwrap();

    // Simulate external process modifying the file on disk.
    let external_doc = MapDocument::new_essay("Externally Edited Essay");
    save_package(&external_doc, &target, &SaveOptions::default()).unwrap();

    // Local edits trigger autosave -> must detect external modification and NOT overwrite.
    edit_node_text(&mut doc, &root_id, "Local Unsaved Edit").unwrap();
    let err = autosave.save(&doc, &assets).unwrap_err();
    assert!(matches!(
        err,
        StorageError::ExternalModificationDetected { .. }
    ));

    let still_external = load_package_with_assets(&target, &PackageLimits::default()).unwrap();
    assert_eq!(
        still_external.document.nodes[0].text,
        "Externally Edited Essay"
    );

    // Save as copy writes a sibling file safely without touching target.
    autosave.save_as_copy(&doc, &assets, &copy_path).unwrap();
    let loaded_copy = load_package_with_assets(&copy_path, &PackageLimits::default()).unwrap();
    assert_eq!(loaded_copy.document.nodes[0].text, "Local Unsaved Edit");

    // Explicit force_overwrite updates target and refreshes tracker fingerprint.
    autosave.force_overwrite(&doc, &assets).unwrap();
    let overwritten = load_package_with_assets(&target, &PackageLimits::default()).unwrap();
    assert_eq!(overwritten.document.nodes[0].text, "Local Unsaved Edit");
}

#[test]
fn m6_save_03_crash_recovery_snapshot_persists_detects_on_startup_and_clears() {
    let dir = tempdir().unwrap();
    let recovery_root = dir.path().join("recovery");
    let original_path = dir.path().join("essay.essaymap");

    let doc1 = MapDocument::new_essay("Uncommitted Essay 1");
    let doc2 = MapDocument::new_essay("Uncommitted Essay 2");

    write_recovery_snapshot(&recovery_root, "doc_1", Some(&original_path), &doc1).unwrap();
    write_recovery_snapshot(&recovery_root, "doc_2", None, &doc2).unwrap();

    let pending = list_pending_recoveries(&recovery_root).unwrap();
    assert_eq!(pending.len(), 2);

    let accepted = accept_recovery(&recovery_root, "doc_1").unwrap();
    assert_eq!(accepted.document, doc1);
    assert_eq!(accepted.original_path, Some(original_path));

    let remaining = list_pending_recoveries(&recovery_root).unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].doc_id, "doc_2");

    discard_recovery(&recovery_root, "doc_2").unwrap();
    assert!(list_pending_recoveries(&recovery_root).unwrap().is_empty());
}

#[test]
fn m6_ver_01_version_history_records_close_and_manual_snapshots_skipping_unchanged_close() {
    let dir = tempdir().unwrap();
    let store = VersionStore::new(dir.path().join("versions"), 30);

    let mut doc = MapDocument::new_essay("Versioned Essay");
    let root_id = doc.root_node_id.clone();
    let assets = BTreeMap::new();

    // First close snapshot records v1.
    let v1 = store
        .record_version("doc_v", &doc, &assets, VersionTrigger::Close, None)
        .unwrap()
        .expect("first close snapshot should be recorded");
    assert_eq!(v1.trigger, VersionTrigger::Close);
    assert_eq!(v1.node_count, 1);

    // Second close with identical content is skipped (no duplicate snapshot).
    let skipped = store
        .record_version("doc_v", &doc, &assets, VersionTrigger::Close, None)
        .unwrap();
    assert!(skipped.is_none());

    // Edit and record manual labelled checkpoint.
    add_child(&mut doc, &root_id, "Body Paragraph").unwrap();
    let v2 = store
        .record_version(
            "doc_v",
            &doc,
            &assets,
            VersionTrigger::Manual,
            Some("Draft 1 complete".to_string()),
        )
        .unwrap()
        .expect("manual snapshot should be recorded");
    assert_eq!(v2.trigger, VersionTrigger::Manual);
    assert_eq!(v2.label.as_deref(), Some("Draft 1 complete"));
    assert_eq!(v2.node_count, 2);

    let versions = store.list_versions("doc_v").unwrap();
    assert_eq!(versions.len(), 2);
}

#[test]
fn m6_ver_02_version_store_deduplicates_sha256_blobs_and_prunes_by_retention() {
    let dir = tempdir().unwrap();
    let store = VersionStore::new(dir.path().join("versions"), 3);

    let mut doc = MapDocument::new_essay("Blob Dedup Essay");
    let root_id = doc.root_node_id.clone();
    let shared_png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 7, 8, 9, 10];
    let (att, blob) = add_node_attachment(
        &mut doc,
        &root_id,
        AttachmentInput {
            filename: "shared.png".to_string(),
            mime_type: "image/png".to_string(),
            kind: AttachmentKind::Image,
            bytes: shared_png.clone(),
            alt_text: None,
        },
    )
    .unwrap();
    let mut assets = BTreeMap::new();
    assets.insert(att.asset_path.clone(), blob);

    // Record 5 distinct manual versions sharing the exact same image blob.
    for i in 1..=5 {
        add_child(&mut doc, &root_id, format!("Revision {i}")).unwrap();
        store
            .record_version(
                "doc_blobs",
                &doc,
                &assets,
                VersionTrigger::Manual,
                Some(format!("v{i}")),
            )
            .unwrap();
    }

    // Retention limit = 3 keeps only the 3 newest versions.
    let versions = store.list_versions("doc_blobs").unwrap();
    assert_eq!(versions.len(), 3);
    assert_eq!(versions[0].label.as_deref(), Some("v3"));
    assert_eq!(versions[2].label.as_deref(), Some("v5"));

    // Content-addressed blobs/ directory stores exactly ONE copy of the shared image.
    let blob_files: Vec<_> = fs::read_dir(store.blobs_dir("doc_blobs"))
        .unwrap()
        .filter_map(Result::ok)
        .collect();
    assert_eq!(blob_files.len(), 1);
}

#[test]
fn m6_ver_03_restoring_version_returns_document_and_creates_pre_restore_safety_snapshot() {
    let dir = tempdir().unwrap();
    let store = VersionStore::new(dir.path().join("versions"), 30);

    let mut doc = MapDocument::new_essay("Initial Outline");
    let root_id = doc.root_node_id.clone();
    let png_bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 1, 2, 3];
    let (att, blob) = add_node_attachment(
        &mut doc,
        &root_id,
        AttachmentInput {
            filename: "diagram.png".to_string(),
            mime_type: "image/png".to_string(),
            kind: AttachmentKind::Image,
            bytes: png_bytes.clone(),
            alt_text: Some("Original diagram".to_string()),
        },
    )
    .unwrap();
    let mut assets = BTreeMap::new();
    assets.insert(att.asset_path.clone(), blob);

    let v1 = store
        .record_version("doc_restore", &doc, &assets, VersionTrigger::Close, None)
        .unwrap()
        .unwrap();
    let v1_doc = doc.clone();

    // Mutate document further.
    add_child(&mut doc, &root_id, "Later Idea").unwrap();
    edit_node_text(&mut doc, &root_id, "Modified Outline").unwrap();

    // Restore v1 while passing current state -> records automatic PreRestore snapshot.
    let restored = store
        .restore_version("doc_restore", &v1.version_id, Some((&doc, &assets)))
        .unwrap();
    assert_eq!(restored.document, v1_doc);
    assert_eq!(restored.assets.get(&att.asset_path), Some(&png_bytes));
    let safety = restored
        .pre_restore_snapshot
        .expect("restore must create a PreRestore safety snapshot");
    assert_eq!(safety.trigger, VersionTrigger::PreRestore);

    let versions = store.list_versions("doc_restore").unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[1].trigger, VersionTrigger::PreRestore);
}
