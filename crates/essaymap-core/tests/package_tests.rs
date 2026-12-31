use std::fs::File;
use std::io::Write;

use essaymap_core::model::{Edge, LayoutMode, MapDocument, Node};
use essaymap_core::package::{
    PackageError, PackageLimits, SaveOptions, load_package, load_package_with_limits, save_package,
};
use essaymap_core::schema::validate_map_json_str;
use serde_json::Map;
use tempfile::tempdir;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

fn sample_document(title: &str) -> MapDocument {
    MapDocument {
        format: "essaymap".to_string(),
        version: 1,
        root_node_id: "n_root".to_string(),
        detached_root_ids: vec![],
        nodes: vec![
            Node {
                id: "n_root".to_string(),
                text: title.to_string(),
                rich_text: None,
                note: None,
                note_rich_text: None,
                links: None,
                attachments: None,
                icon: None,
                style: None,
                metadata: None,
                position: None,
                layout_mode: Some(LayoutMode::Automatic),
                extra: Map::new(),
            },
            Node {
                id: "n_arg1".to_string(),
                text: "First argument".to_string(),
                rich_text: None,
                note: None,
                note_rich_text: None,
                links: None,
                attachments: None,
                icon: None,
                style: None,
                metadata: None,
                position: None,
                layout_mode: Some(LayoutMode::Automatic),
                extra: Map::new(),
            },
        ],
        edges: vec![Edge::Child {
            id: "e1".to_string(),
            source: "n_root".to_string(),
            target: "n_arg1".to_string(),
            order: 0,
        }],
        view: None,
        extra: Map::new(),
    }
}

fn write_raw_zip(path: &std::path::Path, entries: &[(&str, &[u8])]) {
    let file = File::create(path).expect("create raw zip");
    let mut writer = ZipWriter::new(file);
    let opts = SimpleFileOptions::default();
    for (name, bytes) in entries {
        writer.start_file(*name, opts).expect("start zip entry");
        writer.write_all(bytes).expect("write zip entry");
    }
    writer.finish().expect("finish raw zip");
}

#[test]
fn m1_pkg_01_save_and_load_essaymap_package_roundtrips_cleanly() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("essay.essaymap");
    let doc = sample_document("Does technology improve learning?");

    let saved_meta =
        save_package(&doc, &path, &SaveOptions::default()).expect("save_package should succeed");
    assert_eq!(saved_meta.title, "Does technology improve learning?");
    assert_eq!(saved_meta.node_count, 2);
    assert!(!saved_meta.doc_id.is_empty());
    assert!(!saved_meta.app_version.is_empty());
    assert!(!saved_meta.saved_at.is_empty());

    // Inspect ZIP directly to verify canonical entries and schema compliance.
    let file = File::open(&path).expect("open saved zip");
    let mut archive = ZipArchive::new(file).expect("valid zip archive");
    let mut map_json = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("map.json").expect("map.json"),
        &mut map_json,
    )
    .expect("read map.json");
    validate_map_json_str(&map_json).expect("map.json inside package must match v1 schema");
    assert!(archive.by_name("metadata.json").is_ok());

    let loaded = load_package(&path).expect("load_package should succeed");
    assert_eq!(loaded.document, doc);
    assert_eq!(loaded.metadata.title, doc.nodes[0].text);
    assert_eq!(loaded.metadata.node_count, 2);
}

#[test]
fn m1_pkg_02_atomic_save_retains_previous_valid_backup() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("essay.essaymap");
    let backup = dir.path().join("previous.essaymap.bak");

    let doc_v1 = sample_document("Version 1 Title");
    save_package(&doc_v1, &path, &SaveOptions::default()).expect("save v1");

    let doc_v2 = sample_document("Version 2 Title");
    save_package(
        &doc_v2,
        &path,
        &SaveOptions {
            backup_path: Some(backup.clone()),
        },
    )
    .expect("save v2 with backup");

    let loaded_current = load_package(&path).expect("load v2");
    assert_eq!(loaded_current.document.nodes[0].text, "Version 2 Title");

    let loaded_backup = load_package(&backup).expect("load backup v1");
    assert_eq!(loaded_backup.document.nodes[0].text, "Version 1 Title");

    let tmp_path = path.with_extension("essaymap.tmp");
    assert!(
        !tmp_path.exists(),
        "temporary save file must not remain on disk"
    );
}

#[test]
fn m1_pkg_03_failed_save_never_corrupts_existing_file() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("essay.essaymap");

    let valid_v1 = sample_document("Safe Saved Title");
    save_package(&valid_v1, &path, &SaveOptions::default()).expect("initial valid save");

    let mut invalid_v2 = sample_document("Broken Save");
    invalid_v2.version = 99;

    let result = save_package(&invalid_v2, &path, &SaveOptions::default());
    assert!(result.is_err(), "invalid document save must fail");

    let reloaded = load_package(&path).expect("existing valid file must remain intact");
    assert_eq!(reloaded.document, valid_v1);
}

#[test]
fn m1_pkg_04_load_rejects_newer_major_format_version() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("future.essaymap");
    let future_json = br#"{
        "format": "essaymap",
        "version": 2,
        "rootNodeId": "r",
        "detachedRootIds": [],
        "nodes": [{ "id": "r", "text": "Future" }],
        "edges": []
    }"#;
    write_raw_zip(&path, &[("map.json", future_json)]);

    let err = load_package(&path).expect_err("version 2 must be rejected");
    assert!(
        matches!(
            err,
            PackageError::UnsupportedVersion {
                found: 2,
                supported: 1
            }
        ),
        "expected UnsupportedVersion(2, 1), got {err:?}"
    );
}

#[test]
fn m1_pkg_05_load_rejects_invalid_json_or_schema_violation() {
    let dir = tempdir().expect("tempdir");

    let bad_json_path = dir.path().join("malformed.essaymap");
    write_raw_zip(&bad_json_path, &[("map.json", b"{ not valid json")]);
    assert!(load_package(&bad_json_path).is_err());

    let schema_err_path = dir.path().join("missing_root.essaymap");
    write_raw_zip(
        &schema_err_path,
        &[(
            "map.json",
            br#"{"format":"essaymap","version":1,"detachedRootIds":[],"nodes":[{"id":"r","text":"x"}],"edges":[]}"#,
        )],
    );
    assert!(load_package(&schema_err_path).is_err());
}

#[test]
fn m1_pkg_06_load_rejects_zip_path_traversal_entries() {
    let dir = tempdir().expect("tempdir");
    let valid_json = serde_json::to_vec(&sample_document("Safe")).expect("json");

    let bad_paths = [
        "../escape.txt",
        "assets/../../evil.png",
        "C:\\Windows\\evil.txt",
        "/absolute/path.txt",
    ];

    for (idx, bad_entry) in bad_paths.iter().enumerate() {
        let zip_path = dir.path().join(format!("traversal_{idx}.essaymap"));
        write_raw_zip(
            &zip_path,
            &[("map.json", &valid_json), (bad_entry, b"nope")],
        );
        let err = load_package(&zip_path).expect_err("unsafe path must be rejected");
        assert!(
            matches!(err, PackageError::UnsafeArchivePath(_)),
            "entry '{bad_entry}' expected UnsafeArchivePath, got {err:?}"
        );
    }
}

#[test]
fn m1_pkg_07_load_rejects_oversized_zip_entries_above_resource_limits() {
    let dir = tempdir().expect("tempdir");
    let zip_path = dir.path().join("oversized.essaymap");
    let valid_json = serde_json::to_vec(&sample_document("Big")).expect("json");
    let big_asset = vec![b'A'; 4096];
    write_raw_zip(
        &zip_path,
        &[("map.json", &valid_json), ("assets/big.bin", &big_asset)],
    );

    let tight_limits = PackageLimits {
        max_json_bytes: 64 * 1024,
        max_attachment_bytes: 1024,
        max_total_uncompressed_bytes: 64 * 1024,
        max_entries: 10,
    };

    let err = load_package_with_limits(&zip_path, &tight_limits)
        .expect_err("attachment exceeding limit must fail");
    assert!(
        matches!(err, PackageError::ArchiveLimitExceeded { .. }),
        "expected ArchiveLimitExceeded, got {err:?}"
    );
}

#[test]
fn m1_pkg_08_save_rejects_invalid_document_before_writing_disk() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("never_created.essaymap");

    let mut invalid = sample_document("Empty nodes");
    invalid.nodes.clear();

    assert!(save_package(&invalid, &path, &SaveOptions::default()).is_err());
    assert!(
        !path.exists(),
        "target file must not be created for invalid doc"
    );
    assert!(
        !path.with_extension("essaymap.tmp").exists(),
        "tmp file must not be created for invalid doc"
    );
}
