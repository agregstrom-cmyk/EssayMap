use essaymap_core::model::{
    Attachment, AttachmentKind, Edge, LayoutMode, MapDocument, Node, Position, RichTextSpan,
};
use essaymap_core::schema::validate_map_json_str;
use serde_json::{Map, Value, json};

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
fn m0_mod_01_roundtrip_prd_reference_document_is_lossless() {
    let parsed = MapDocument::from_json_str(PRD_REFERENCE_JSON)
        .expect("PRD reference JSON should deserialise");
    let serialised = parsed
        .to_json_string_pretty()
        .expect("MapDocument should serialise cleanly");

    validate_map_json_str(&serialised).expect("round-tripped JSON must pass v1 schema");

    let reparsed = MapDocument::from_json_str(&serialised)
        .expect("round-tripped JSON should deserialise identically");
    assert_eq!(parsed, reparsed);
    assert_eq!(reparsed.root_node_id, "n_root");
    assert_eq!(reparsed.detached_root_ids, vec!["n_detached"]);
    assert_eq!(reparsed.nodes.len(), 4);
    assert_eq!(reparsed.edges.len(), 3);
}

#[test]
fn m0_mod_02_roundtrip_preserves_unknown_extension_fields() {
    let input = json!({
        "format": "essaymap",
        "version": 1,
        "rootNodeId": "n_root",
        "detachedRootIds": [],
        "customRootExtension": { "sourceApp": "plugin-x" },
        "nodes": [
            {
                "id": "n_root",
                "text": "Essay Title",
                "style": { "fontSize": 18, "customStyleProp": "wide" },
                "metadata": { "tags": ["thesis"], "teacherCommentId": 99 },
                "customNodeProp": "keep-me"
            }
        ],
        "edges": [],
        "view": {
            "zoom": 1.0,
            "viewport": { "x": 0, "y": 0 },
            "collapsedNodeIds": [],
            "customViewProp": "split"
        }
    });

    let doc = MapDocument::from_json_str(&input.to_string()).expect("should parse");
    let out_str = doc.to_json_string_pretty().expect("should serialise");
    let out_val: Value = serde_json::from_str(&out_str).expect("valid JSON");

    assert_eq!(out_val["customRootExtension"]["sourceApp"], "plugin-x");
    assert_eq!(out_val["nodes"][0]["style"]["customStyleProp"], "wide");
    assert_eq!(out_val["nodes"][0]["metadata"]["teacherCommentId"], 99);
    assert_eq!(out_val["nodes"][0]["customNodeProp"], "keep-me");
    assert_eq!(out_val["view"]["customViewProp"], "split");
}

#[test]
fn m0_mod_03_child_edge_serialises_directionally_with_order() {
    let edge = Edge::Child {
        id: "e_child".to_string(),
        source: "n_parent".to_string(),
        target: "n_child".to_string(),
        order: 2,
    };

    let val = serde_json::to_value(&edge).expect("should serialise child edge");
    assert_eq!(val["type"], "child");
    assert_eq!(val["source"], "n_parent");
    assert_eq!(val["target"], "n_child");
    assert_eq!(val["order"], 2);
}

#[test]
fn m0_mod_04_cross_link_edge_serialises_without_order() {
    let edge = Edge::CrossLink {
        id: "e_link".to_string(),
        source: "n_a".to_string(),
        target: "n_b".to_string(),
        label: Some("supports".to_string()),
    };

    let val = serde_json::to_value(&edge).expect("should serialise cross-link edge");
    assert_eq!(val["type"], "cross-link");
    assert_eq!(val["source"], "n_a");
    assert_eq!(val["target"], "n_b");
    assert_eq!(val["label"], "supports");
    assert!(
        val.get("order").is_none(),
        "cross-link must not carry order"
    );
}

#[test]
fn m0_mod_05_node_position_preserves_root_relative_coordinates_and_null() {
    let doc = MapDocument {
        format: "essaymap".to_string(),
        version: 1,
        root_node_id: "n_root".to_string(),
        detached_root_ids: vec![],
        nodes: vec![
            Node {
                id: "n_root".to_string(),
                text: "Root".to_string(),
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
                id: "n_left".to_string(),
                text: "Left Branch".to_string(),
                rich_text: None,
                note: None,
                note_rich_text: None,
                links: None,
                attachments: None,
                icon: None,
                style: None,
                metadata: None,
                position: Some(Position {
                    x: -320.5,
                    y: 145.0,
                }),
                layout_mode: Some(LayoutMode::Manual),
                extra: Map::new(),
            },
        ],
        edges: vec![Edge::Child {
            id: "e1".to_string(),
            source: "n_root".to_string(),
            target: "n_left".to_string(),
            order: 0,
        }],
        view: None,
        extra: Map::new(),
    };

    let json_str = doc.to_json_string_pretty().expect("serialise");
    validate_map_json_str(&json_str).expect("must match v1 schema");

    let reparsed = MapDocument::from_json_str(&json_str).expect("deserialise");
    assert_eq!(reparsed.nodes[0].position, None);
    assert_eq!(reparsed.nodes[0].layout_mode, Some(LayoutMode::Automatic));
    assert_eq!(
        reparsed.nodes[1].position,
        Some(Position {
            x: -320.5,
            y: 145.0
        })
    );
    assert_eq!(reparsed.nodes[1].layout_mode, Some(LayoutMode::Manual));
}

#[test]
fn m0_mod_06_rich_text_spans_and_attachments_roundtrip() {
    let doc = MapDocument {
        format: "essaymap".to_string(),
        version: 1,
        root_node_id: "n_root".to_string(),
        detached_root_ids: vec![],
        nodes: vec![Node {
            id: "n_root".to_string(),
            text: "Key Evidence".to_string(),
            rich_text: Some(vec![
                RichTextSpan {
                    text: "Key ".to_string(),
                    bold: Some(true),
                    italic: None,
                    underline: None,
                    colour: Some("#111827".to_string()),
                    highlight: None,
                    href: None,
                },
                RichTextSpan {
                    text: "Evidence".to_string(),
                    bold: None,
                    italic: Some(true),
                    underline: Some(true),
                    colour: None,
                    highlight: Some("#FEF08A".to_string()),
                    href: None,
                },
            ]),
            note: Some("Read the original study".to_string()),
            note_rich_text: Some(vec![
                RichTextSpan {
                    text: "Read the ".to_string(),
                    bold: None,
                    italic: None,
                    underline: None,
                    colour: None,
                    highlight: None,
                    href: None,
                },
                RichTextSpan {
                    text: "original study".to_string(),
                    bold: None,
                    italic: None,
                    underline: Some(true),
                    colour: None,
                    highlight: None,
                    href: Some("https://example.org/study".to_string()),
                },
            ]),
            links: None,
            attachments: Some(vec![
                Attachment {
                    id: "att_1".to_string(),
                    kind: AttachmentKind::Image,
                    filename: "diagram.png".to_string(),
                    asset_path: "assets/abc123-diagram.png".to_string(),
                    mime_type: "image/png".to_string(),
                    size_bytes: 204800,
                    alt_text: Some("Causal loop diagram".to_string()),
                    sha256: Some("abc123".to_string()),
                },
                Attachment {
                    id: "att_2".to_string(),
                    kind: AttachmentKind::File,
                    filename: "source.pdf".to_string(),
                    asset_path: "assets/def456-source.pdf".to_string(),
                    mime_type: "application/pdf".to_string(),
                    size_bytes: 1024000,
                    alt_text: None,
                    sha256: Some("def456".to_string()),
                },
            ]),
            icon: Some("evidence".to_string()),
            style: None,
            metadata: None,
            position: None,
            layout_mode: Some(LayoutMode::Automatic),
            extra: Map::new(),
        }],
        edges: vec![],
        view: None,
        extra: Map::new(),
    };

    let json_str = doc.to_json_string_pretty().expect("serialise");
    validate_map_json_str(&json_str).expect("must match v1 schema");
    let reparsed = MapDocument::from_json_str(&json_str).expect("deserialise");
    assert_eq!(doc, reparsed);
}
