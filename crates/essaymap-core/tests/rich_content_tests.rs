use std::collections::HashSet;

use essaymap_core::invariants::validate_invariants;
use essaymap_core::model::{
    MapDocument, NodeMetadata, NodeShape, NodeStyle, RichTextSpan, TextAlignment,
};
use essaymap_core::ops::{add_child, disconnect_branch};
use essaymap_core::rich_content::{
    CURATED_ICONS, RichContentError, add_node_link, add_node_tag, remove_node_tag, set_node_icon,
    set_node_note_rich_text, set_node_rich_text, set_node_style, validate_url,
};
use essaymap_core::schema::validate_map_json_str;
use essaymap_core::session::{DocumentSession, EditCommand};
use serde_json::{Map, Value};

#[test]
fn m5_rich_01_rich_text_and_note_spans_sync_plain_text_and_validate_schema() {
    let mut doc = MapDocument::new_essay("Climate Essay");
    let root_id = doc.root_node_id.clone();

    set_node_rich_text(
        &mut doc,
        &root_id,
        vec![
            RichTextSpan {
                text: "Climate ".to_string(),
                bold: Some(true),
                italic: None,
                underline: None,
                colour: Some("#1D4ED8".to_string()),
                highlight: None,
                href: None,
            },
            RichTextSpan {
                text: "Policy".to_string(),
                bold: None,
                italic: Some(true),
                underline: None,
                colour: None,
                highlight: Some("#FEF08A".to_string()),
                href: None,
            },
        ],
    )
    .unwrap();

    set_node_note_rich_text(
        &mut doc,
        &root_id,
        vec![
            RichTextSpan {
                text: "See ".to_string(),
                bold: None,
                italic: None,
                underline: None,
                colour: None,
                highlight: None,
                href: None,
            },
            RichTextSpan {
                text: "IPCC Report".to_string(),
                bold: None,
                italic: None,
                underline: Some(true),
                colour: None,
                highlight: None,
                href: Some("https://www.ipcc.ch".to_string()),
            },
        ],
    )
    .unwrap();

    let root = doc.nodes.iter().find(|n| n.id == root_id).unwrap();
    assert_eq!(root.text, "Climate Policy");
    assert_eq!(root.note.as_deref(), Some("See IPCC Report"));
    assert_eq!(root.rich_text.as_ref().unwrap().len(), 2);
    assert_eq!(root.note_rich_text.as_ref().unwrap().len(), 2);

    let json = doc.to_json_string_pretty().unwrap();
    assert!(!json.contains("<strong>"));
    validate_map_json_str(&json).unwrap();
}

#[test]
fn m5_rich_02_hyperlink_validation_allows_safe_schemes_and_rejects_unsafe_urls() {
    assert!(validate_url("https://example.ac.uk/paper").is_ok());
    assert!(validate_url("http://example.org").is_ok());
    assert!(validate_url("mailto:tutor@example.ac.uk").is_ok());

    for unsafe_url in [
        "javascript:alert(1)",
        "JAVASCRIPT:void(0)",
        "data:text/html,<script>alert(1)</script>",
        "file:///C:/Windows/System32/cmd.exe",
        "vbscript:msgbox(1)",
        "   ",
    ] {
        assert!(
            matches!(
                validate_url(unsafe_url),
                Err(RichContentError::UnsafeUrl(_))
            ),
            "expected UnsafeUrl for '{unsafe_url}'"
        );
    }

    let mut doc = MapDocument::new_essay("Links Essay");
    let root_id = doc.root_node_id.clone();

    add_node_link(
        &mut doc,
        &root_id,
        "https://example.ac.uk/source",
        Some("Primary Source".to_string()),
    )
    .unwrap();

    let err = add_node_link(&mut doc, &root_id, "javascript:alert(1)", None).unwrap_err();
    assert!(matches!(err, RichContentError::UnsafeUrl(_)));

    let span_err = set_node_note_rich_text(
        &mut doc,
        &root_id,
        vec![RichTextSpan {
            text: "Bad link".to_string(),
            bold: None,
            italic: None,
            underline: None,
            colour: None,
            highlight: None,
            href: Some("javascript:alert(1)".to_string()),
        }],
    )
    .unwrap_err();
    assert!(matches!(span_err, RichContentError::UnsafeUrl(_)));

    let root = doc.nodes.iter().find(|n| n.id == root_id).unwrap();
    assert_eq!(root.links.as_ref().unwrap().len(), 1);
    assert!(root.note_rich_text.is_none());
}

#[test]
fn m5_rich_03_node_styling_validates_bounds_and_supports_undo_redo() {
    let doc = MapDocument::new_essay("Styled Essay");
    let root_id = doc.root_node_id.clone();
    let mut session = DocumentSession::new(doc);

    let invalid_small = NodeStyle {
        font_size: Some(6.0),
        ..Default::default()
    };
    assert!(
        session
            .execute(EditCommand::SetNodeStyle {
                node_id: root_id.clone(),
                style: invalid_small,
            })
            .is_err()
    );

    let invalid_large = NodeStyle {
        font_size: Some(96.0),
        ..Default::default()
    };
    assert!(
        session
            .execute(EditCommand::SetNodeStyle {
                node_id: root_id.clone(),
                style: invalid_large,
            })
            .is_err()
    );

    let valid_style = NodeStyle {
        font_family: Some("OpenDyslexic".to_string()),
        fallback_font: None,
        font_size: Some(18.0),
        alignment: Some(TextAlignment::Centre),
        shape: Some(NodeShape::Pill),
        colour: Some("#111827".to_string()),
        fill_colour: Some("#E0F2FE".to_string()),
        border_colour: Some("#0369A1".to_string()),
        bold: Some(true),
        extra: Map::new(),
    };
    session
        .execute(EditCommand::SetNodeStyle {
            node_id: root_id.clone(),
            style: valid_style,
        })
        .unwrap();

    let styled_root = session
        .document()
        .nodes
        .iter()
        .find(|n| n.id == root_id)
        .unwrap();
    let applied = styled_root.style.as_ref().unwrap();
    assert_eq!(applied.shape, Some(NodeShape::Pill));
    assert_eq!(applied.alignment, Some(TextAlignment::Centre));
    assert_eq!(applied.fallback_font.as_deref(), Some("Segoe UI"));

    assert!(session.undo());
    assert!(
        session
            .document()
            .nodes
            .iter()
            .find(|n| n.id == root_id)
            .unwrap()
            .style
            .is_none()
    );

    assert!(session.redo());
    assert_eq!(
        session
            .document()
            .nodes
            .iter()
            .find(|n| n.id == root_id)
            .unwrap()
            .style
            .as_ref()
            .unwrap()
            .font_size,
        Some(18.0)
    );
}

#[test]
fn m5_rich_04_curated_16_icon_catalogue_validates_and_clears_node_icons() {
    assert_eq!(
        CURATED_ICONS.len(),
        16,
        "curated v1.0 icon catalogue must contain exactly 16 built-in icons"
    );
    let unique_ids: HashSet<&str> = CURATED_ICONS.iter().map(|icon| icon.id).collect();
    assert_eq!(unique_ids.len(), 16);
    for icon in CURATED_ICONS {
        assert!(!icon.label.trim().is_empty());
    }

    let mut doc = MapDocument::new_essay("Icon Essay");
    let root_id = doc.root_node_id.clone();

    set_node_icon(&mut doc, &root_id, Some("evidence")).unwrap();
    assert_eq!(doc.nodes[0].icon.as_deref(), Some("evidence"));

    let unknown_err = set_node_icon(&mut doc, &root_id, Some("nonexistent-icon")).unwrap_err();
    assert!(matches!(unknown_err, RichContentError::UnknownIcon(_)));

    set_node_icon(&mut doc, &root_id, None).unwrap();
    assert!(doc.nodes[0].icon.is_none());
}

#[test]
fn m5_rich_05_node_tags_deduplicate_preserve_extra_metadata_and_undo() {
    let mut doc = MapDocument::new_essay("Tagged Essay");
    let root_id = doc.root_node_id.clone();
    let mut extra = Map::new();
    extra.insert("futureField".to_string(), Value::String("kept".to_string()));
    doc.nodes[0].metadata = Some(NodeMetadata {
        tags: None,
        created_at: None,
        updated_at: None,
        extra,
    });

    assert!(add_node_tag(&mut doc, &root_id, "  Primary source  ").unwrap());
    assert!(!add_node_tag(&mut doc, &root_id, "primary source").unwrap());
    assert!(add_node_tag(&mut doc, &root_id, "Chapter 1").unwrap());

    let mut session = DocumentSession::new(doc);
    session
        .execute(EditCommand::RemoveNodeTag {
            node_id: root_id.clone(),
            tag: "Chapter 1".to_string(),
        })
        .unwrap();

    let meta = session.document().nodes[0].metadata.as_ref().unwrap();
    assert_eq!(
        meta.tags.as_deref(),
        Some(&["Primary source".to_string()][..])
    );
    assert_eq!(
        meta.extra.get("futureField"),
        Some(&Value::String("kept".to_string()))
    );

    assert!(session.undo());
    assert_eq!(
        session.document().nodes[0]
            .metadata
            .as_ref()
            .unwrap()
            .tags
            .as_ref()
            .unwrap()
            .len(),
        2
    );

    let mut doc_after = session.document().clone();
    assert!(remove_node_tag(&mut doc_after, &root_id, "Primary source").unwrap());
    assert!(!remove_node_tag(&mut doc_after, &root_id, "Missing").unwrap());
}

#[test]
fn m5_rich_06_rich_content_mutations_preserve_all_12_invariants_and_schema() {
    let mut doc = MapDocument::new_essay("Complete Essay");
    let root_id = doc.root_node_id.clone();
    let child_id = add_child(&mut doc, &root_id, "Main Argument").unwrap();
    let detached_id = add_child(&mut doc, &root_id, "Side Note").unwrap();
    disconnect_branch(&mut doc, &detached_id).unwrap();

    set_node_icon(&mut doc, &child_id, Some("argument")).unwrap();
    add_node_tag(&mut doc, &child_id, "Key claim").unwrap();
    add_node_link(
        &mut doc,
        &child_id,
        "https://example.ac.uk/ref",
        Some("Reference".to_string()),
    )
    .unwrap();
    set_node_style(
        &mut doc,
        &detached_id,
        NodeStyle {
            shape: Some(NodeShape::Rounded),
            font_size: Some(14.0),
            alignment: Some(TextAlignment::Left),
            ..Default::default()
        },
    )
    .unwrap();
    set_node_note_rich_text(
        &mut doc,
        &detached_id,
        vec![RichTextSpan {
            text: "Follow up later".to_string(),
            bold: None,
            italic: Some(true),
            underline: None,
            colour: None,
            highlight: None,
            href: None,
        }],
    )
    .unwrap();

    validate_invariants(&doc).unwrap();
    let json = doc.to_json_string_pretty().unwrap();
    validate_map_json_str(&json).unwrap();
}
