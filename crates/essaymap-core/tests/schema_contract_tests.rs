use essaymap_core::schema::{map_v1_schema, validate_map_json_str, validate_map_json_value};
use serde_json::json;

const PRD_REFERENCE_JSON: &str = r##"{
  "format": "essaymap",
  "version": 1,
  "rootNodeId": "n_root",
  "detachedRootIds": ["n_detached"],
  "nodes": [
    {
      "id": "n_root",
      "text": "Does social media harm teenagers?",
      "note": "Essay question",
      "style": {
        "fontFamily": "OpenDyslexic",
        "fallbackFont": "Segoe UI",
        "fontSize": 20,
        "colour": "#1F2933",
        "bold": true
      },
      "metadata": { "tags": ["essay"] },
      "position": null,
      "layoutMode": "automatic"
    },
    {
      "id": "n_argument",
      "text": "Social media can increase anxiety",
      "note": "Develop this as the first main argument",
      "metadata": { "tags": ["argument"] },
      "position": { "x": 420, "y": 240 },
      "layoutMode": "manual"
    },
    {
      "id": "n_evidence",
      "text": "Evidence from study X",
      "note": "Add the full citation before submission",
      "metadata": { "tags": ["evidence"] }
    },
    {
      "id": "n_detached",
      "text": "Possible counterargument",
      "note": "Not yet connected to the essay structure"
    }
  ],
  "edges": [
    {
      "id": "e1",
      "type": "child",
      "source": "n_root",
      "target": "n_argument",
      "order": 0
    },
    {
      "id": "e2",
      "type": "child",
      "source": "n_argument",
      "target": "n_evidence",
      "order": 0
    },
    {
      "id": "e3",
      "type": "cross-link",
      "source": "n_evidence",
      "target": "n_root",
      "label": "relates to question"
    }
  ],
  "view": {
    "zoom": 1.0,
    "viewport": { "x": 0, "y": 0 },
    "collapsedNodeIds": []
  }
}"##;

#[test]
fn m0_sch_01_schema_accepts_prd_reference_document() {
    let schema = map_v1_schema().expect("schema should load cleanly");
    assert_eq!(schema["title"], "EssayMap Canonical Document v1");
    validate_map_json_str(PRD_REFERENCE_JSON)
        .expect("PRD §7.2 reference document must pass schema validation");
}

#[test]
fn m0_sch_02_schema_accepts_minimal_valid_document() {
    let doc = json!({
        "format": "essaymap",
        "version": 1,
        "rootNodeId": "n_root",
        "detachedRootIds": [],
        "nodes": [
            { "id": "n_root", "text": "Minimal Essay" }
        ],
        "edges": []
    });

    validate_map_json_value(&doc).expect("minimal valid document must pass");
}

#[test]
fn m0_sch_03_schema_accepts_rich_text_notes_icons_and_attachments() {
    let doc = json!({
        "format": "essaymap",
        "version": 1,
        "rootNodeId": "n_root",
        "detachedRootIds": [],
        "nodes": [
            {
                "id": "n_root",
                "text": "Essay Title",
                "richText": [
                    { "text": "Essay ", "bold": true, "colour": "#111827" },
                    { "text": "Title", "italic": true, "underline": true, "highlight": "#FEF08A" }
                ],
                "note": "See study at https://example.org",
                "noteRichText": [
                    { "text": "See study at " },
                    { "text": "Example Study", "href": "https://example.org", "underline": true }
                ],
                "icon": "evidence",
                "links": [
                    { "url": "https://example.org/paper", "label": "Paper" }
                ],
                "attachments": [
                    {
                        "id": "att_img_1",
                        "kind": "image",
                        "filename": "chart.png",
                        "assetPath": "assets/a1b2c3-chart.png",
                        "mimeType": "image/png",
                        "sizeBytes": 1048576,
                        "altText": "Survey results bar chart",
                        "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
                    },
                    {
                        "id": "att_file_1",
                        "kind": "file",
                        "filename": "notes.pdf",
                        "assetPath": "assets/d4e5f6-notes.pdf",
                        "mimeType": "application/pdf",
                        "sizeBytes": 26214400
                    }
                ]
            }
        ],
        "edges": []
    });

    validate_map_json_value(&doc).expect("rich text, notes, icons, and attachments must pass");
}

#[test]
fn m0_sch_04_schema_accepts_unknown_metadata_and_extension_fields() {
    let doc = json!({
        "format": "essaymap",
        "version": 1,
        "rootNodeId": "n_root",
        "detachedRootIds": [],
        "futureTopLevelFlag": true,
        "nodes": [
            {
                "id": "n_root",
                "text": "Essay Title",
                "style": { "fontSize": 18, "futureStyleToken": "calm" },
                "metadata": { "tags": ["thesis"], "externalId": "abc-123" },
                "futureNodeField": 42
            }
        ],
        "edges": [],
        "view": {
            "zoom": 1.25,
            "viewport": { "x": -10, "y": 20 },
            "collapsedNodeIds": [],
            "futureViewMode": "focus"
        }
    });

    validate_map_json_value(&doc).expect("unknown extension fields must be allowed per §9.8");
}

#[test]
fn m0_sch_05_schema_rejects_invalid_format_or_version() {
    let cases = vec![
        json!({ "format": "other", "version": 1, "rootNodeId": "r", "detachedRootIds": [], "nodes": [{ "id": "r", "text": "x" }], "edges": [] }),
        json!({ "format": "essaymap", "version": 2, "rootNodeId": "r", "detachedRootIds": [], "nodes": [{ "id": "r", "text": "x" }], "edges": [] }),
        json!({ "format": "essaymap", "version": 0, "rootNodeId": "r", "detachedRootIds": [], "nodes": [{ "id": "r", "text": "x" }], "edges": [] }),
        json!({ "format": "essaymap", "version": "1", "rootNodeId": "r", "detachedRootIds": [], "nodes": [{ "id": "r", "text": "x" }], "edges": [] }),
        json!({ "format": "essaymap", "rootNodeId": "r", "detachedRootIds": [], "nodes": [{ "id": "r", "text": "x" }], "edges": [] }),
    ];

    for (idx, doc) in cases.iter().enumerate() {
        assert!(
            validate_map_json_value(doc).is_err(),
            "case {idx} with invalid format/version must be rejected"
        );
    }
}

#[test]
fn m0_sch_06_schema_rejects_missing_required_top_level_fields() {
    let cases = vec![
        json!({ "format": "essaymap", "version": 1, "detachedRootIds": [], "nodes": [{ "id": "r", "text": "x" }], "edges": [] }),
        json!({ "format": "essaymap", "version": 1, "rootNodeId": "r", "nodes": [{ "id": "r", "text": "x" }], "edges": [] }),
        json!({ "format": "essaymap", "version": 1, "rootNodeId": "r", "detachedRootIds": [], "edges": [] }),
        json!({ "format": "essaymap", "version": 1, "rootNodeId": "r", "detachedRootIds": [], "nodes": [], "edges": [] }),
        json!({ "format": "essaymap", "version": 1, "rootNodeId": "r", "detachedRootIds": [], "nodes": [{ "id": "r", "text": "x" }] }),
    ];

    for (idx, doc) in cases.iter().enumerate() {
        assert!(
            validate_map_json_value(doc).is_err(),
            "case {idx} missing required top-level field must be rejected"
        );
    }
}

#[test]
fn m0_sch_07_schema_rejects_malformed_edges() {
    let malformed_edges = vec![
        json!({ "id": "e1", "type": "child", "source": "r", "target": "c" }),
        json!({ "id": "e1", "type": "child", "source": "r", "target": "c", "order": -1 }),
        json!({ "id": "e1", "type": "child", "source": "r", "target": "c", "order": 1.5 }),
        json!({ "id": "e1", "type": "parent", "source": "r", "target": "c", "order": 0 }),
        json!({ "id": "e1", "type": "cross-link", "source": "r" }),
        json!({ "id": "e1", "type": "cross-link", "target": "c" }),
    ];

    for (idx, edge) in malformed_edges.into_iter().enumerate() {
        let doc = json!({
            "format": "essaymap",
            "version": 1,
            "rootNodeId": "r",
            "detachedRootIds": [],
            "nodes": [{ "id": "r", "text": "R" }, { "id": "c", "text": "C" }],
            "edges": [edge]
        });
        assert!(
            validate_map_json_value(&doc).is_err(),
            "malformed edge case {idx} must be rejected"
        );
    }
}

#[test]
fn m0_sch_08_schema_rejects_invalid_position_and_layout_mode() {
    let bad_nodes = vec![
        json!({ "id": "r", "text": "R", "layoutMode": "floating" }),
        json!({ "id": "r", "text": "R", "position": { "x": 10 } }),
        json!({ "id": "r", "text": "R", "position": { "x": "10", "y": 20 } }),
    ];

    for (idx, node) in bad_nodes.into_iter().enumerate() {
        let doc = json!({
            "format": "essaymap",
            "version": 1,
            "rootNodeId": "r",
            "detachedRootIds": [],
            "nodes": [node],
            "edges": []
        });
        assert!(
            validate_map_json_value(&doc).is_err(),
            "invalid position/layoutMode case {idx} must be rejected"
        );
    }
}

#[test]
fn m0_sch_09_schema_rejects_oversized_or_unsafe_attachments() {
    let bad_attachments = vec![
        json!({
            "id": "a1", "kind": "file", "filename": "huge.pdf",
            "assetPath": "assets/huge.pdf", "mimeType": "application/pdf",
            "sizeBytes": 26214401
        }),
        json!({
            "id": "a2", "kind": "file", "filename": "secret.txt",
            "assetPath": "../secret.txt", "mimeType": "text/plain",
            "sizeBytes": 12
        }),
        json!({
            "id": "a3", "kind": "image", "filename": "evil.png",
            "assetPath": "assets/../../evil.png", "mimeType": "image/png",
            "sizeBytes": 12
        }),
        json!({
            "id": "a4", "kind": "file", "filename": "win.ini",
            "assetPath": "C:\\Windows\\win.ini", "mimeType": "text/plain",
            "sizeBytes": 12
        }),
        json!({
            "id": "a5", "kind": "image", "filename": "outside.png",
            "assetPath": "other/outside.png", "mimeType": "image/png",
            "sizeBytes": 12
        }),
    ];

    for (idx, att) in bad_attachments.into_iter().enumerate() {
        let doc = json!({
            "format": "essaymap",
            "version": 1,
            "rootNodeId": "r",
            "detachedRootIds": [],
            "nodes": [{ "id": "r", "text": "R", "attachments": [att] }],
            "edges": []
        });
        assert!(
            validate_map_json_value(&doc).is_err(),
            "unsafe/oversized attachment case {idx} must be rejected"
        );
    }
}

#[test]
fn m0_sch_10_schema_rejects_duplicate_detached_root_ids() {
    let doc = json!({
        "format": "essaymap",
        "version": 1,
        "rootNodeId": "r",
        "detachedRootIds": ["d1", "d1"],
        "nodes": [{ "id": "r", "text": "R" }, { "id": "d1", "text": "D1" }],
        "edges": []
    });

    assert!(validate_map_json_value(&doc).is_err());
}

#[test]
fn m0_sch_11_schema_rejects_invalid_rich_text_span() {
    let bad_spans = vec![
        json!({ "bold": true }),
        json!({ "text": "hello", "innerHtml": "<script>alert(1)</script>" }),
    ];

    for (idx, span) in bad_spans.into_iter().enumerate() {
        let doc = json!({
            "format": "essaymap",
            "version": 1,
            "rootNodeId": "r",
            "detachedRootIds": [],
            "nodes": [{ "id": "r", "text": "hello", "richText": [span] }],
            "edges": []
        });
        assert!(
            validate_map_json_value(&doc).is_err(),
            "invalid richText span case {idx} must be rejected"
        );
    }
}
