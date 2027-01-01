use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use essaymap_core::model::MapDocument;
use essaymap_core::ops::add_child;
use essaymap_wasm::facade::{
    export_docx_payload, export_png_payload, export_structured_payload, import_document,
    load_essaymap_bytes, package_to_essaymap_bytes, validate_document,
};

#[test]
fn m9_core_06_wasm_facade_handles_packaging_exports_imports_and_validation_errors() {
    let mut doc = MapDocument::new_essay("WASM Facade Essay");
    let root_id = doc.root_node_id.clone();
    add_child(&mut doc, &root_id, "First Argument").unwrap();
    let doc_json = doc.to_json_string_pretty().unwrap();

    // 1. Validate valid & invalid document.
    validate_document(&doc_json).expect("valid document");
    assert!(validate_document("{not-json}").is_err());

    // 2. Package & reload .essaymap bytes.
    let zip_bytes = package_to_essaymap_bytes(&doc_json, "{}").expect("package bytes");
    let loaded = load_essaymap_bytes(&zip_bytes).expect("load package bytes");
    assert!(loaded.document_json.contains("WASM Facade Essay"));
    assert!(loaded.metadata_json.contains("WASM Facade Essay"));

    // 3. Export DOCX, Markdown, OPML, PNG.
    let docx = export_docx_payload(&doc_json, "", "{}").expect("docx export");
    let docx_bytes = BASE64.decode(&docx.bytes_base64).expect("decode docx b64");
    assert_eq!(&docx_bytes[0..4], b"PK\x03\x04");
    assert_eq!(docx.exported_nodes, 2);

    let md = export_structured_payload("markdown", &doc_json, "").expect("md export");
    assert!(md.content.contains("# WASM Facade Essay"));

    let opml = export_structured_payload("opml", &doc_json, "").expect("opml export");
    assert!(opml.content.contains("<opml"));

    assert!(export_structured_payload("pdf", &doc_json, "").is_err());

    let png = export_png_payload(&doc_json, "").expect("png export");
    let png_bytes = BASE64.decode(&png.bytes_base64).expect("decode png b64");
    assert_eq!(&png_bytes[0..8], b"\x89PNG\r\n\x1a\n");

    // 4. Import Markdown with multi-root filename fallback.
    let imported = import_document("markdown", "Essay Plan.md", "# Point A\n# Point B")
        .expect("import markdown");
    assert!(imported.contains("Essay Plan"));
}
