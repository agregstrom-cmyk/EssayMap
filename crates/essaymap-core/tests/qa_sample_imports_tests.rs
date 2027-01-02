use std::fs;
use std::path::PathBuf;

use essaymap_core::import::{import_indented_text, import_map_json, import_markdown, import_opml};
use essaymap_core::invariants::validate_invariants;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn qa_fix_13_sample_import_pack_parses_all_four_formats_cleanly() {
    let sample_dir = workspace_root().join("docs/sample-imports");

    let md_raw = fs::read_to_string(sample_dir.join("sample-essay.md"))
        .expect("docs/sample-imports/sample-essay.md must exist");
    let md_doc = import_markdown(&md_raw, "sample-essay.md").expect("import sample markdown");
    validate_invariants(&md_doc).expect("sample markdown invariants");
    assert!(md_doc.nodes.len() >= 4);

    let opml_raw = fs::read_to_string(sample_dir.join("sample-essay.opml"))
        .expect("docs/sample-imports/sample-essay.opml must exist");
    let opml_doc = import_opml(&opml_raw, "sample-essay.opml").expect("import sample opml");
    validate_invariants(&opml_doc).expect("sample opml invariants");
    assert!(opml_doc.nodes.len() >= 4);

    let txt_raw = fs::read_to_string(sample_dir.join("sample-essay.txt"))
        .expect("docs/sample-imports/sample-essay.txt must exist");
    let txt_doc =
        import_indented_text(&txt_raw, "sample-essay.txt").expect("import sample indented text");
    validate_invariants(&txt_doc).expect("sample text invariants");
    assert!(txt_doc.nodes.len() >= 4);

    let json_raw = fs::read_to_string(sample_dir.join("sample-essay.map.json"))
        .expect("docs/sample-imports/sample-essay.map.json must exist");
    let json_doc = import_map_json(&json_raw).expect("import sample map.json");
    validate_invariants(&json_doc).expect("sample map.json invariants");
    assert!(json_doc.nodes.len() >= 4);
}
