use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Write};
use std::path::PathBuf;

use essaymap_core::export::docx::{DocxPreset, FullDocxExportOptions, export_docx_to_bytes};
use essaymap_core::export::markdown::{MarkdownExportOptions, export_markdown};
use essaymap_core::export::opml::{OpmlExportOptions, export_opml};
use essaymap_core::export::png::{PngExportOptions, export_png_bytes};
use essaymap_core::import::{import_indented_text, import_map_json, import_markdown, import_opml};
use essaymap_core::model::{AttachmentKind, MapDocument, NodeAttachment};
use essaymap_core::ops::add_child;
use essaymap_core::package::{
    PackageError, PackageLimits, load_package_from_bytes, save_package_to_bytes,
};
use essaymap_core::rich_content::add_node_attachment;
use serde_json::Value;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

fn minimal_valid_png() -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 2, 2);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("png header");
    writer
        .write_image_data(&[255u8; 16])
        .expect("png pixel data");
    drop(writer);
    out
}

#[test]
fn m9_core_01_package_to_and_from_bytes_roundtrips_document_metadata_and_prunes_orphans() {
    let mut doc = MapDocument::new_essay("Climate Change Essay");
    let root_id = doc.root_node_id.clone();
    let child_id = add_child(&mut doc, &root_id, "Evidence").expect("add child");

    let png_bytes = minimal_valid_png();
    let asset_path = "assets/chart.png".to_string();
    let att = NodeAttachment {
        id: "att_1".to_string(),
        kind: AttachmentKind::Image,
        filename: "chart.png".to_string(),
        asset_path: asset_path.clone(),
        mime_type: "image/png".to_string(),
        byte_size: png_bytes.len() as u64,
        sha256: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".to_string(),
        alt_text: Some("CO2 trend chart".to_string()),
    };
    add_node_attachment(&mut doc, &child_id, att).expect("attach image");

    let mut assets = BTreeMap::new();
    assets.insert(asset_path.clone(), png_bytes.clone());
    assets.insert("assets/orphan.png".to_string(), vec![1, 2, 3, 4]);

    let (zip_bytes, metadata) = save_package_to_bytes(&doc, &assets).expect("save to bytes");
    assert_eq!(metadata.title, "Climate Change Essay");
    assert_eq!(metadata.node_count, 2);

    let loaded =
        load_package_from_bytes(&zip_bytes, &PackageLimits::default()).expect("load from bytes");
    assert_eq!(loaded.document.root_node_id, doc.root_node_id);
    assert_eq!(loaded.document.nodes.len(), 2);
    assert_eq!(loaded.metadata.title, "Climate Change Essay");
    assert_eq!(loaded.assets.get(&asset_path), Some(&png_bytes));
    assert!(
        !loaded.assets.contains_key("assets/orphan.png"),
        "orphan assets must be pruned during in-memory packaging"
    );
}

#[test]
fn m9_core_02_load_package_from_bytes_enforces_security_limits_and_version_checks() {
    // 1. Path traversal rejected.
    let mut bad_path_zip = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut bad_path_zip);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        writer.start_file("../escape.txt", opts).unwrap();
        writer.write_all(b"evil").unwrap();
        writer.finish().unwrap();
    }
    let err = load_package_from_bytes(&bad_path_zip.into_inner(), &PackageLimits::default())
        .expect_err("path traversal must fail");
    assert!(matches!(err, PackageError::UnsafeArchivePath(_)));

    // 2. Unsupported future format version rejected.
    let mut future_zip = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut future_zip);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        writer.start_file("map.json", opts).unwrap();
        writer
            .write_all(br#"{"version": 2, "rootNodeId": "n1", "nodes": [], "edges": []}"#)
            .unwrap();
        writer.finish().unwrap();
    }
    let err = load_package_from_bytes(&future_zip.into_inner(), &PackageLimits::default())
        .expect_err("future format version must fail");
    assert!(matches!(
        err,
        PackageError::UnsupportedVersion {
            found: 2,
            supported: 1
        }
    ));

    // 3. Entry size limits enforced.
    let doc = MapDocument::new_essay("Tiny Limit Test");
    let (zip_bytes, _) = save_package_to_bytes(&doc, &BTreeMap::new()).unwrap();
    let strict_limits = PackageLimits {
        max_json_bytes: 16,
        ..PackageLimits::default()
    };
    let err = load_package_from_bytes(&zip_bytes, &strict_limits)
        .expect_err("oversized JSON entry must fail");
    assert!(matches!(err, PackageError::ArchiveLimitExceeded { .. }));
}

#[test]
fn m9_core_03_export_docx_to_bytes_produces_valid_word_ooxml_with_images_and_warnings() {
    let mut doc = MapDocument::new_essay("Industrial Revolution");
    let root_id = doc.root_node_id.clone();
    let child_id = add_child(&mut doc, &root_id, "Steam Power").unwrap();

    let png_bytes = minimal_valid_png();
    add_node_attachment(
        &mut doc,
        &child_id,
        NodeAttachment {
            id: "att_ok".to_string(),
            kind: AttachmentKind::Image,
            filename: "engine.png".to_string(),
            asset_path: "assets/engine.png".to_string(),
            mime_type: "image/png".to_string(),
            byte_size: png_bytes.len() as u64,
            sha256: "0".repeat(64),
            alt_text: Some("Steam engine diagram".to_string()),
        },
    )
    .unwrap();
    add_node_attachment(
        &mut doc,
        &child_id,
        NodeAttachment {
            id: "att_missing".to_string(),
            kind: AttachmentKind::Image,
            filename: "missing.png".to_string(),
            asset_path: "assets/missing.png".to_string(),
            mime_type: "image/png".to_string(),
            byte_size: 128,
            sha256: "1".repeat(64),
            alt_text: Some("Missing figure".to_string()),
        },
    )
    .unwrap();

    let mut assets = BTreeMap::new();
    assets.insert("assets/engine.png".to_string(), png_bytes);

    let opts = FullDocxExportOptions {
        preset: DocxPreset::EssayOutline,
        include_images: true,
        include_notes: true,
        ..Default::default()
    };

    let (docx_bytes, report) =
        export_docx_to_bytes(&doc, &assets, &opts).expect("in-memory docx export");
    assert!(!docx_bytes.is_empty());
    assert_eq!(report.exported_nodes, 2);
    assert!(
        !report.warnings.is_empty(),
        "missing asset should produce non-fatal warning"
    );

    let mut archive = ZipArchive::new(Cursor::new(docx_bytes)).expect("valid docx zip");
    assert!(archive.by_name("word/document.xml").is_ok());
    assert!(archive.by_name("word/numbering.xml").is_ok());
    assert!(archive.by_name("word/media/image1.png").is_ok());
}

#[test]
fn m9_core_04_in_memory_markdown_opml_and_png_exports_succeed_without_disk() {
    let mut doc = MapDocument::new_essay("Ethics of AI");
    let root_id = doc.root_node_id.clone();
    add_child(&mut doc, &root_id, "Accountability").unwrap();

    let (md, md_report) = export_markdown(&doc, &MarkdownExportOptions::default()).unwrap();
    assert!(md.contains("# Ethics of AI"));
    assert!(md.contains("## Accountability"));
    assert_eq!(md_report.exported_nodes, 2);

    let (opml, opml_report) = export_opml(&doc, &OpmlExportOptions::default()).unwrap();
    assert!(opml.contains("<opml"));
    assert!(opml.contains("Ethics of AI"));
    assert_eq!(opml_report.exported_nodes, 2);

    let (png_bytes, png_report) = export_png_bytes(
        &doc,
        &PngExportOptions {
            scale: 2,
            transparent_background: true,
        },
    )
    .unwrap();
    assert_eq!(&png_bytes[0..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(png_report.exported_nodes, 2);
}

#[test]
fn m9_core_05_in_memory_importers_parse_all_formats_with_filename_root_fallback() {
    let doc = MapDocument::new_essay("Original");
    let raw_json = doc.to_json_string_pretty().unwrap();
    let from_json = import_map_json(&raw_json).expect("import map.json");
    assert_eq!(from_json.nodes.len(), 1);

    let opml = r#"<?xml version="1.0" encoding="UTF-8"?>
<opml version="2.0"><head><title>Plan</title></head><body>
  <outline text="History Essay"><outline text="Causes" /></outline>
</body></opml>"#;
    let from_opml = import_opml(opml, "history.opml").expect("import opml");
    assert_eq!(from_opml.nodes.len(), 2);

    let md = "# Intro\n# Body\n## Evidence";
    let from_md = import_markdown(md, "Term Paper.md").expect("import markdown");
    let md_root = from_md
        .nodes
        .iter()
        .find(|n| n.id == from_md.root_node_id)
        .unwrap();
    assert_eq!(md_root.text, "Term Paper");

    let txt = "Point One\n  Detail A\nPoint Two";
    let from_txt = import_indented_text(txt, "Notes Outline.txt").expect("import indented text");
    let txt_root = from_txt
        .nodes
        .iter()
        .find(|n| n.id == from_txt.root_node_id)
        .unwrap();
    assert_eq!(txt_root.text, "Notes Outline");
}

#[test]
fn m9_core_08_verifies_pwa_manifest_offline_service_worker_and_pages_workflow() {
    let root = workspace_root();

    // 1. Web App Manifest: standalone UK English PWA with .essaymap file handler.
    let manifest_raw = fs::read_to_string(root.join("ui/public/manifest.webmanifest"))
        .expect("ui/public/manifest.webmanifest must exist");
    let manifest: Value =
        serde_json::from_str(&manifest_raw).expect("manifest.webmanifest must be valid JSON");
    assert_eq!(manifest["name"], "EssayMap");
    assert_eq!(manifest["display"], "standalone");
    assert_eq!(manifest["lang"], "en-GB");
    let file_handlers = manifest["file_handlers"]
        .as_array()
        .expect("manifest must declare file_handlers for .essaymap");
    assert!(
        file_handlers
            .iter()
            .any(|fh| fh["accept"]["application/vnd.essaymap+zip"]
                .as_array()
                .is_some_and(|exts| exts.iter().any(|e| e == ".essaymap"))),
        "manifest file_handlers must accept .essaymap"
    );

    // 2. Service Worker: strict same-origin offline caching with zero external URLs.
    let sw = fs::read_to_string(root.join("ui/public/sw.js")).expect("ui/public/sw.js must exist");
    assert!(sw.contains("caches.open"));
    assert!(sw.contains("self.location.origin"));
    assert!(
        !sw.contains("https://") && !sw.contains("http://"),
        "offline service worker must not reference external network URLs"
    );

    // 3. GitHub Pages static deployment workflow.
    let pages_yml = fs::read_to_string(root.join(".github/workflows/pages.yml"))
        .expect(".github/workflows/pages.yml must exist");
    assert!(pages_yml.contains("wasm-pack"));
    assert!(pages_yml.contains("deploy-pages"));
    assert!(pages_yml.contains("essaymap-pwa-dist"));
}
