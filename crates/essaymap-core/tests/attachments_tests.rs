use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;

use essaymap_core::model::{AttachmentKind, MapDocument};
use essaymap_core::ops::add_child;
use essaymap_core::package::{
    DEFAULT_MAX_ATTACHMENT_BYTES, PackageError, PackageLimits, SaveOptions,
    load_package_with_assets, save_package_with_assets,
};
use essaymap_core::rich_content::{
    AttachmentInput, RichContentError, add_node_attachment, compute_sha256_hex,
};
use essaymap_core::schema::validate_map_json_str;
use essaymap_core::session::{DocumentSession, EditCommand};
use tempfile::tempdir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

#[test]
fn m5_att_01_attach_image_and_file_records_safe_asset_path_size_and_sha256() {
    let mut doc = MapDocument::new_essay("Evidence Essay");
    let root_id = doc.root_node_id.clone();

    let png_bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3, 4];
    let (img_att, stored_img) = add_node_attachment(
        &mut doc,
        &root_id,
        AttachmentInput {
            filename: "climate chart.png".to_string(),
            mime_type: "image/png".to_string(),
            kind: AttachmentKind::Image,
            bytes: png_bytes.clone(),
            alt_text: Some("Global temperature anomaly chart".to_string()),
        },
    )
    .unwrap();

    assert_eq!(img_att.kind, AttachmentKind::Image);
    assert!(img_att.asset_path.starts_with("assets/"));
    assert!(img_att.asset_path.ends_with(".png"));
    assert_eq!(img_att.size_bytes, png_bytes.len() as u64);
    assert_eq!(
        img_att.sha256.as_deref(),
        Some(compute_sha256_hex(&png_bytes).as_str())
    );
    assert_eq!(
        img_att.alt_text.as_deref(),
        Some("Global temperature anomaly chart")
    );
    assert_eq!(stored_img, png_bytes);

    let pdf_bytes = b"%PDF-1.7 sample essay source".to_vec();
    let (file_att, _) = add_node_attachment(
        &mut doc,
        &root_id,
        AttachmentInput {
            filename: "smith_2024.pdf".to_string(),
            mime_type: "application/pdf".to_string(),
            kind: AttachmentKind::File,
            bytes: pdf_bytes.clone(),
            alt_text: None,
        },
    )
    .unwrap();
    assert_eq!(file_att.kind, AttachmentKind::File);
    assert_eq!(file_att.size_bytes, pdf_bytes.len() as u64);

    let json = doc.to_json_string_pretty().unwrap();
    validate_map_json_str(&json).unwrap();
}

#[test]
fn m5_att_02_rejects_attachment_exceeding_25_mb_limit() {
    let mut doc = MapDocument::new_essay("Large File Essay");
    let root_id = doc.root_node_id.clone();

    let oversized = vec![0u8; (DEFAULT_MAX_ATTACHMENT_BYTES + 1) as usize];
    let err = add_node_attachment(
        &mut doc,
        &root_id,
        AttachmentInput {
            filename: "too_large.png".to_string(),
            mime_type: "image/png".to_string(),
            kind: AttachmentKind::Image,
            bytes: oversized,
            alt_text: None,
        },
    )
    .unwrap_err();

    assert!(matches!(err, RichContentError::AttachmentTooLarge { .. }));
    assert!(doc.nodes[0].attachments.is_none());
}

#[test]
fn m5_att_03_sanitises_unsafe_filenames_against_path_traversal() {
    let mut doc = MapDocument::new_essay("Security Essay");
    let root_id = doc.root_node_id.clone();

    for raw_name in [
        "../../etc/passwd.png",
        r"C:\Windows\System32\report.pdf",
        "bad\0name.txt",
    ] {
        let (att, _) = add_node_attachment(
            &mut doc,
            &root_id,
            AttachmentInput {
                filename: raw_name.to_string(),
                mime_type: "application/octet-stream".to_string(),
                kind: AttachmentKind::File,
                bytes: b"safe payload".to_vec(),
                alt_text: None,
            },
        )
        .unwrap();

        assert!(att.asset_path.starts_with("assets/"));
        assert!(!att.asset_path.contains(".."));
        assert!(!att.asset_path.contains('\\'));
        assert!(!att.asset_path.contains(':'));
        assert!(!att.asset_path.contains('\0'));
        assert!(!att.filename.contains(".."));
        assert!(!att.filename.contains('\0'));
    }

    let json = doc.to_json_string_pretty().unwrap();
    validate_map_json_str(&json).unwrap();
}

#[test]
fn m5_att_04_essaymap_package_round_trips_binary_assets_byte_for_byte() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("with_assets.essaymap");

    let mut doc = MapDocument::new_essay("Illustrated Essay");
    let root_id = doc.root_node_id.clone();
    let mut assets = BTreeMap::new();

    let img_bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 42, 99, 128];
    let (img_att, stored_img) = add_node_attachment(
        &mut doc,
        &root_id,
        AttachmentInput {
            filename: "diagram.png".to_string(),
            mime_type: "image/png".to_string(),
            kind: AttachmentKind::Image,
            bytes: img_bytes.clone(),
            alt_text: Some("Essay structure diagram".to_string()),
        },
    )
    .unwrap();
    assets.insert(img_att.asset_path.clone(), stored_img);

    let txt_bytes = b"Primary bibliography notes".to_vec();
    let (file_att, stored_txt) = add_node_attachment(
        &mut doc,
        &root_id,
        AttachmentInput {
            filename: "bib.txt".to_string(),
            mime_type: "text/plain".to_string(),
            kind: AttachmentKind::File,
            bytes: txt_bytes.clone(),
            alt_text: None,
        },
    )
    .unwrap();
    assets.insert(file_att.asset_path.clone(), stored_txt);

    save_package_with_assets(&doc, &assets, &path, &SaveOptions::default()).unwrap();

    let loaded = load_package_with_assets(&path, &PackageLimits::default()).unwrap();
    assert_eq!(loaded.document, doc);
    assert_eq!(loaded.assets.len(), 2);
    assert_eq!(loaded.assets.get(&img_att.asset_path), Some(&img_bytes));
    assert_eq!(loaded.assets.get(&file_att.asset_path), Some(&txt_bytes));
}

#[test]
fn m5_att_05_removing_attachment_or_node_prunes_orphaned_assets_and_supports_undo() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("pruned.essaymap");

    let mut doc = MapDocument::new_essay("Pruning Essay");
    let root_id = doc.root_node_id.clone();
    let child_id = add_child(&mut doc, &root_id, "Temporary Branch").unwrap();

    let mut assets = BTreeMap::new();
    let (root_att, root_blob) = add_node_attachment(
        &mut doc,
        &root_id,
        AttachmentInput {
            filename: "keep_then_remove.png".to_string(),
            mime_type: "image/png".to_string(),
            kind: AttachmentKind::Image,
            bytes: b"png-1".to_vec(),
            alt_text: None,
        },
    )
    .unwrap();
    assets.insert(root_att.asset_path.clone(), root_blob);

    let (child_att, child_blob) = add_node_attachment(
        &mut doc,
        &child_id,
        AttachmentInput {
            filename: "child_file.txt".to_string(),
            mime_type: "text/plain".to_string(),
            kind: AttachmentKind::File,
            bytes: b"txt-2".to_vec(),
            alt_text: None,
        },
    )
    .unwrap();
    assets.insert(child_att.asset_path.clone(), child_blob);

    let mut session = DocumentSession::new(doc);
    session
        .execute(EditCommand::RemoveNodeAttachment {
            node_id: root_id.clone(),
            attachment_id: root_att.id.clone(),
        })
        .unwrap();
    session
        .execute(EditCommand::DeleteSubtree {
            node_id: child_id.clone(),
        })
        .unwrap();

    // Save with full asset map: unreferenced blobs must be pruned from the saved ZIP!
    save_package_with_assets(session.document(), &assets, &path, &SaveOptions::default()).unwrap();
    let loaded = load_package_with_assets(&path, &PackageLimits::default()).unwrap();
    assert!(loaded.assets.is_empty());

    // Undo restores both child node and root attachment metadata.
    assert!(session.undo());
    assert!(session.undo());
    assert_eq!(
        session.document().nodes[0]
            .attachments
            .as_ref()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn m5_att_06_rejects_tampered_package_with_oversized_or_traversal_asset_entry() {
    let dir = tempdir().unwrap();
    let doc = MapDocument::new_essay("Tamper Test");
    let map_json = doc.to_json_string_pretty().unwrap();

    // 1. Path traversal inside assets/
    let traversal_path = dir.path().join("traversal.essaymap");
    {
        let file = File::create(&traversal_path).unwrap();
        let mut writer = ZipWriter::new(file);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        writer.start_file("map.json", opts).unwrap();
        writer.write_all(map_json.as_bytes()).unwrap();
        writer.start_file("assets/../evil.png", opts).unwrap();
        writer.write_all(b"evil").unwrap();
        writer.finish().unwrap();
    }
    let err = load_package_with_assets(&traversal_path, &PackageLimits::default()).unwrap_err();
    assert!(matches!(err, PackageError::UnsafeArchivePath(_)));

    // 2. Oversized asset exceeding custom limit
    let oversized_path = dir.path().join("oversized.essaymap");
    {
        let file = File::create(&oversized_path).unwrap();
        let mut writer = ZipWriter::new(file);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        writer.start_file("map.json", opts).unwrap();
        writer.write_all(map_json.as_bytes()).unwrap();
        writer.start_file("assets/big.png", opts).unwrap();
        writer.write_all(&vec![b'A'; 4096]).unwrap();
        writer.finish().unwrap();
    }
    let strict_limits = PackageLimits {
        max_attachment_bytes: 1024,
        ..PackageLimits::default()
    };
    let err2 = load_package_with_assets(&oversized_path, &strict_limits).unwrap_err();
    assert!(matches!(err2, PackageError::ArchiveLimitExceeded { .. }));
}
