use essaymap_core::model::{Edge, LayoutMode, MapDocument, ViewState};
use essaymap_core::ops::{OpsError, add_child, add_sibling, edit_node_text, project_outline};
use essaymap_core::schema::validate_map_json_str;

#[test]
fn m1_ops_01_new_essay_creates_valid_single_root_document() {
    let doc = MapDocument::new_essay("Does AI help students?");
    let json = doc.to_json_string_pretty().expect("serialise");
    validate_map_json_str(&json).expect("new essay must satisfy v1 schema");

    assert_eq!(doc.format, "essaymap");
    assert_eq!(doc.version, 1);
    assert_eq!(doc.nodes.len(), 1);
    assert_eq!(doc.edges.len(), 0);
    assert!(doc.detached_root_ids.is_empty());
    assert_eq!(doc.nodes[0].id, doc.root_node_id);
    assert_eq!(doc.nodes[0].text, "Does AI help students?");
    assert_eq!(doc.nodes[0].position, None);
    assert_eq!(doc.nodes[0].layout_mode, Some(LayoutMode::Automatic));
}

#[test]
fn m1_ops_02_add_child_appends_directional_edge_with_contiguous_order() {
    let mut doc = MapDocument::new_essay("Essay Question");
    let root = doc.root_node_id.clone();

    let c0 = add_child(&mut doc, &root, "Argument 1").expect("c0");
    let c1 = add_child(&mut doc, &root, "Argument 2").expect("c1");
    let c2 = add_child(&mut doc, &root, "Argument 3").expect("c2");

    assert_ne!(c0, c1);
    assert_ne!(c1, c2);
    assert_eq!(doc.nodes.len(), 4);

    let child_edges: Vec<(&str, &str, u32)> = doc
        .edges
        .iter()
        .filter_map(|e| match e {
            Edge::Child {
                source,
                target,
                order,
                ..
            } => Some((source.as_str(), target.as_str(), *order)),
            Edge::CrossLink { .. } => None,
        })
        .collect();

    assert_eq!(
        child_edges,
        vec![
            (root.as_str(), c0.as_str(), 0),
            (root.as_str(), c1.as_str(), 1),
            (root.as_str(), c2.as_str(), 2),
        ]
    );
}

#[test]
fn m1_ops_03_add_sibling_inserts_immediately_after_target_and_reindexes() {
    let mut doc = MapDocument::new_essay("Essay Question");
    let root = doc.root_node_id.clone();

    let a = add_child(&mut doc, &root, "A").expect("a");
    let b = add_child(&mut doc, &root, "B").expect("b");
    let c = add_sibling(&mut doc, &a, "C").expect("insert C after A");

    let outline = project_outline(&doc);
    let titles: Vec<&str> = outline.iter().map(|item| item.text.as_str()).collect();
    assert_eq!(titles, vec!["Essay Question", "A", "C", "B"]);

    // Verify contiguous order on underlying edges.
    let order_of = |target_id: &str| {
        doc.edges.iter().find_map(|e| match e {
            Edge::Child { target, order, .. } if target == target_id => Some(*order),
            _ => None,
        })
    };
    assert_eq!(order_of(&a), Some(0));
    assert_eq!(order_of(&c), Some(1));
    assert_eq!(order_of(&b), Some(2));

    let root_sibling_err = add_sibling(&mut doc, &root, "Illegal");
    assert_eq!(root_sibling_err, Err(OpsError::CannotAddSiblingToRoot));
}

#[test]
fn m1_ops_04_edit_node_text_updates_target_without_changing_structure() {
    let mut doc = MapDocument::new_essay("Original Root");
    let root = doc.root_node_id.clone();
    let child = add_child(&mut doc, &root, "Original Child").expect("child");
    let edges_before = doc.edges.clone();

    edit_node_text(&mut doc, &child, "Updated Child").expect("edit child");
    assert_eq!(
        doc.nodes.iter().find(|n| n.id == child).unwrap().text,
        "Updated Child"
    );
    assert_eq!(doc.edges, edges_before);

    assert_eq!(
        edit_node_text(&mut doc, "n_missing", "Nope"),
        Err(OpsError::NodeNotFound("n_missing".to_string()))
    );
}

#[test]
fn m1_ops_05_outline_projection_preserves_depth_and_sibling_order() {
    let mut doc = MapDocument::new_essay("Root");
    let root = doc.root_node_id.clone();
    let a = add_child(&mut doc, &root, "First").expect("a");
    let b = add_child(&mut doc, &root, "Second").expect("b");
    let a1 = add_child(&mut doc, &a, "First-Sub-1").expect("a1");
    let a2 = add_child(&mut doc, &a, "First-Sub-2").expect("a2");

    // Deliberately reverse edge storage order to prove projection sorts by `order`.
    doc.edges.reverse();

    let outline = project_outline(&doc);
    let summary: Vec<(&str, usize, usize, usize)> = outline
        .iter()
        .map(|i| {
            (
                i.text.as_str(),
                i.level,
                i.sibling_position,
                i.sibling_count,
            )
        })
        .collect();

    assert_eq!(
        summary,
        vec![
            ("Root", 0, 1, 1),
            ("First", 1, 1, 2),
            ("First-Sub-1", 2, 1, 2),
            ("First-Sub-2", 2, 2, 2),
            ("Second", 1, 2, 2),
        ]
    );
    assert_eq!(outline[2].node_id, a1);
    assert_eq!(outline[3].node_id, a2);
    assert_eq!(outline[4].node_id, b);
}

#[test]
fn m1_ops_06_outline_projection_ignores_cross_links_and_includes_collapsed() {
    let mut doc = MapDocument::new_essay("Root");
    let root = doc.root_node_id.clone();
    let arg = add_child(&mut doc, &root, "Argument").expect("arg");
    let ev = add_child(&mut doc, &arg, "Evidence").expect("ev");

    doc.edges.push(Edge::CrossLink {
        id: "xl_1".to_string(),
        source: ev.clone(),
        target: root.clone(),
        label: Some("supports thesis".to_string()),
    });
    doc.view = Some(ViewState {
        zoom: Some(1.0),
        viewport: None,
        collapsed_node_ids: Some(vec![arg.clone()]),
        extra: Default::default(),
    });

    let outline = project_outline(&doc);
    let ids: Vec<&str> = outline.iter().map(|i| i.node_id.as_str()).collect();
    assert_eq!(ids, vec![root.as_str(), arg.as_str(), ev.as_str()]);
}
