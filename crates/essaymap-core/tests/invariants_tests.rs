use essaymap_core::invariants::{InvariantViolation, validate_invariants};
use essaymap_core::model::{Edge, LayoutMode, MapDocument, Node, ViewState};
use essaymap_core::ops::{
    add_child, add_cross_link, add_parent, add_sibling, copy_branch, delete_node_only,
    delete_subtree, demote_node, disconnect_branch, move_branch, paste_branch, project_outline,
    promote_node, reconnect_branch, reorder_sibling,
};
use serde_json::Map;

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
    { "id": "e1", "type": "child", "source": "n_root", "target": "n_argument", "order": 0 },
    { "id": "e2", "type": "child", "source": "n_argument", "target": "n_evidence", "order": 0 },
    { "id": "e3", "type": "cross-link", "source": "n_evidence", "target": "n_root", "label": "relates to question" }
  ],
  "view": { "zoom": 1.0, "viewport": { "x": 0, "y": 0 }, "collapsedNodeIds": [] }
}"##;

fn make_node(id: &str, text: &str) -> Node {
    Node {
        id: id.to_string(),
        text: text.to_string(),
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
    }
}

#[test]
fn m2_inv_01_rejects_duplicate_node_ids_and_edge_ids() {
    let mut dup_node_doc = MapDocument::new_essay("Root");
    dup_node_doc.nodes.push(make_node("n_root", "Duplicate"));
    let errs = validate_invariants(&dup_node_doc).expect_err("duplicate node ID must fail");
    assert!(
        errs.iter()
            .any(|v| matches!(v, InvariantViolation::DuplicateNodeId(id) if id == "n_root"))
    );

    let mut dup_edge_doc = MapDocument::new_essay("Root");
    dup_edge_doc.nodes.push(make_node("n1", "A"));
    dup_edge_doc.nodes.push(make_node("n2", "B"));
    dup_edge_doc.edges.push(Edge::Child {
        id: "e_dup".to_string(),
        source: "n_root".to_string(),
        target: "n1".to_string(),
        order: 0,
    });
    dup_edge_doc.edges.push(Edge::Child {
        id: "e_dup".to_string(),
        source: "n_root".to_string(),
        target: "n2".to_string(),
        order: 1,
    });
    let errs = validate_invariants(&dup_edge_doc).expect_err("duplicate edge ID must fail");
    assert!(
        errs.iter()
            .any(|v| matches!(v, InvariantViolation::DuplicateEdgeId(id) if id == "e_dup"))
    );
}

#[test]
fn m2_inv_02_rejects_edges_with_missing_endpoints() {
    let mut doc = MapDocument::new_essay("Root");
    doc.edges.push(Edge::CrossLink {
        id: "xl_bad".to_string(),
        source: "n_root".to_string(),
        target: "n_ghost".to_string(),
        label: None,
    });

    let errs = validate_invariants(&doc).expect_err("missing endpoint must fail");
    assert!(errs.iter().any(|v| matches!(
        v,
        InvariantViolation::MissingEdgeEndpoint { edge_id, node_id }
        if edge_id == "xl_bad" && node_id == "n_ghost"
    )));
}

#[test]
fn m2_inv_03_rejects_missing_primary_root_or_incoming_edge_to_root() {
    let mut missing_root = MapDocument::new_essay("Root");
    missing_root.root_node_id = "n_absent".to_string();
    let errs = validate_invariants(&missing_root).expect_err("missing root must fail");
    assert!(
        errs.iter()
            .any(|v| matches!(v, InvariantViolation::MissingPrimaryRoot(id) if id == "n_absent"))
    );

    let mut parented_root = MapDocument::new_essay("Root");
    parented_root.nodes.push(make_node("n_other", "Other"));
    parented_root.edges.push(Edge::Child {
        id: "e_bad".to_string(),
        source: "n_other".to_string(),
        target: "n_root".to_string(),
        order: 0,
    });
    let errs = validate_invariants(&parented_root).expect_err("root with parent must fail");
    assert!(
        errs.iter()
            .any(|v| matches!(v, InvariantViolation::PrimaryRootHasParent(id) if id == "n_root"))
    );
}

#[test]
fn m2_inv_04_rejects_node_with_multiple_hierarchical_parents() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "A").unwrap();
    let b = add_child(&mut doc, "n_root", "B").unwrap();
    let shared = add_child(&mut doc, &a, "Shared").unwrap();
    doc.edges.push(Edge::Child {
        id: "e_extra_parent".to_string(),
        source: b,
        target: shared.clone(),
        order: 0,
    });

    let errs = validate_invariants(&doc).expect_err("node with 2 parents must fail");
    assert!(errs.iter().any(|v| matches!(
        v,
        InvariantViolation::MultipleParents { node_id, parent_count }
        if node_id == &shared && *parent_count == 2
    )));
}

#[test]
fn m2_inv_05_rejects_invalid_detached_roots() {
    let mut missing_det = MapDocument::new_essay("Root");
    missing_det.detached_root_ids.push("n_missing".to_string());
    let errs = validate_invariants(&missing_det).expect_err("missing detached root must fail");
    assert!(
        errs.iter()
            .any(|v| matches!(v, InvariantViolation::InvalidDetachedRoot(id) if id == "n_missing"))
    );

    let mut root_as_det = MapDocument::new_essay("Root");
    root_as_det.detached_root_ids.push("n_root".to_string());
    let errs = validate_invariants(&root_as_det).expect_err("primary root cannot be detached");
    assert!(
        errs.iter()
            .any(|v| matches!(v, InvariantViolation::InvalidDetachedRoot(id) if id == "n_root"))
    );

    let mut attached_det = MapDocument::new_essay("Root");
    let child = add_child(&mut attached_det, "n_root", "Child").unwrap();
    attached_det.detached_root_ids.push(child.clone());
    let errs = validate_invariants(&attached_det)
        .expect_err("detached root with incoming child edge must fail");
    assert!(
        errs.iter()
            .any(|v| matches!(v, InvariantViolation::DetachedRootHasParent(id) if id == &child))
    );
}

#[test]
fn m2_inv_06_rejects_child_edge_cycles() {
    // Self-loop on a non-root node.
    let mut self_loop = MapDocument::new_essay("Root");
    self_loop.nodes.push(make_node("n_self", "Self"));
    self_loop.edges.push(Edge::Child {
        id: "e_self".to_string(),
        source: "n_self".to_string(),
        target: "n_self".to_string(),
        order: 0,
    });
    let errs = validate_invariants(&self_loop).expect_err("self-loop must fail");
    assert!(
        errs.iter()
            .any(|v| matches!(v, InvariantViolation::ChildCycleDetected(_)))
    );

    // Multi-hop cycle A -> B -> C -> A.
    let mut cycle = MapDocument::new_essay("Root");
    cycle.nodes.push(make_node("a", "A"));
    cycle.nodes.push(make_node("b", "B"));
    cycle.nodes.push(make_node("c", "C"));
    cycle.edges.push(Edge::Child {
        id: "e1".to_string(),
        source: "a".to_string(),
        target: "b".to_string(),
        order: 0,
    });
    cycle.edges.push(Edge::Child {
        id: "e2".to_string(),
        source: "b".to_string(),
        target: "c".to_string(),
        order: 0,
    });
    cycle.edges.push(Edge::Child {
        id: "e3".to_string(),
        source: "c".to_string(),
        target: "a".to_string(),
        order: 0,
    });
    let errs = validate_invariants(&cycle).expect_err("multi-hop cycle must fail");
    assert!(
        errs.iter()
            .any(|v| matches!(v, InvariantViolation::ChildCycleDetected(_)))
    );
}

#[test]
fn m2_inv_07_rejects_unreachable_orphan_nodes() {
    let mut doc = MapDocument::new_essay("Root");
    doc.nodes.push(make_node("n_orphan", "Orphan"));

    let errs = validate_invariants(&doc).expect_err("orphan node must fail");
    assert!(
        errs.iter()
            .any(|v| matches!(v, InvariantViolation::UnreachableNode(id) if id == "n_orphan"))
    );
}

#[test]
fn m2_inv_08_rejects_non_contiguous_or_duplicate_sibling_order() {
    let mut gap_doc = MapDocument::new_essay("Root");
    gap_doc.nodes.push(make_node("a", "A"));
    gap_doc.nodes.push(make_node("b", "B"));
    gap_doc.edges.push(Edge::Child {
        id: "e1".to_string(),
        source: "n_root".to_string(),
        target: "a".to_string(),
        order: 0,
    });
    gap_doc.edges.push(Edge::Child {
        id: "e2".to_string(),
        source: "n_root".to_string(),
        target: "b".to_string(),
        order: 2,
    });
    let errs = validate_invariants(&gap_doc).expect_err("gap in sibling order must fail");
    assert!(
        errs.iter()
            .any(|v| matches!(v, InvariantViolation::InvalidSiblingOrder { .. }))
    );

    let mut dup_order_doc = MapDocument::new_essay("Root");
    dup_order_doc.nodes.push(make_node("a", "A"));
    dup_order_doc.nodes.push(make_node("b", "B"));
    dup_order_doc.edges.push(Edge::Child {
        id: "e1".to_string(),
        source: "n_root".to_string(),
        target: "a".to_string(),
        order: 0,
    });
    dup_order_doc.edges.push(Edge::Child {
        id: "e2".to_string(),
        source: "n_root".to_string(),
        target: "b".to_string(),
        order: 0,
    });
    let errs = validate_invariants(&dup_order_doc).expect_err("duplicate sibling order must fail");
    assert!(
        errs.iter()
            .any(|v| matches!(v, InvariantViolation::InvalidSiblingOrder { .. }))
    );
}

#[test]
fn m2_inv_09_accepts_cross_links_without_affecting_hierarchy() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "A").unwrap();
    let a1 = add_child(&mut doc, &a, "A1").unwrap();
    doc.edges.push(Edge::CrossLink {
        id: "xl_back".to_string(),
        source: a1.clone(),
        target: "n_root".to_string(),
        label: Some("back to thesis".to_string()),
    });

    validate_invariants(&doc).expect("valid cross-link must pass all invariants");
    let outline = project_outline(&doc);
    assert_eq!(outline.len(), 3);
    assert_eq!(outline[2].node_id, a1);
    assert_eq!(outline[2].level, 2);
}

#[test]
fn m2_inv_10_collapsed_nodes_do_not_violate_invariants_or_hide_outline_data() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "A").unwrap();
    let a1 = add_child(&mut doc, &a, "A1").unwrap();
    doc.view = Some(ViewState {
        zoom: Some(1.0),
        viewport: None,
        collapsed_node_ids: Some(vec![a.clone()]),
        extra: Map::new(),
    });

    validate_invariants(&doc).expect("collapsed state must preserve invariants");
    let outline = project_outline(&doc);
    assert!(outline.iter().any(|item| item.node_id == a1));
}

#[test]
fn m2_inv_11_accepts_prd_reference_document_with_zero_violations() {
    let doc = MapDocument::from_json_str(PRD_REFERENCE_JSON).expect("parse PRD doc");
    validate_invariants(&doc).expect("PRD §7.2 reference doc must satisfy all 12 invariants");
}

#[test]
fn m2_inv_12_sequence_of_edits_preserves_all_12_invariants_at_every_step() {
    let mut doc = MapDocument::new_essay("Essay");
    validate_invariants(&doc).unwrap();

    let a = add_child(&mut doc, "n_root", "Arg A").unwrap();
    validate_invariants(&doc).unwrap();

    let b = add_sibling(&mut doc, &a, "Arg B").unwrap();
    validate_invariants(&doc).unwrap();

    let a1 = add_child(&mut doc, &a, "Ev A1").unwrap();
    validate_invariants(&doc).unwrap();

    let p = add_parent(&mut doc, &a1, "Mid").unwrap();
    validate_invariants(&doc).unwrap();

    reorder_sibling(&mut doc, &b, 0).unwrap();
    validate_invariants(&doc).unwrap();

    demote_node(&mut doc, &a).unwrap();
    validate_invariants(&doc).unwrap();

    promote_node(&mut doc, &a).unwrap();
    validate_invariants(&doc).unwrap();

    let xl = add_cross_link(&mut doc, &a1, &b, Some("links".to_string())).unwrap();
    validate_invariants(&doc).unwrap();
    assert!(!xl.is_empty());

    disconnect_branch(&mut doc, &a).unwrap();
    validate_invariants(&doc).unwrap();

    let clip = copy_branch(&doc, &a).unwrap();
    let _pasted = paste_branch(&mut doc, &clip, &b, None).unwrap();
    validate_invariants(&doc).unwrap();

    reconnect_branch(&mut doc, &a, "n_root", 1).unwrap();
    validate_invariants(&doc).unwrap();

    move_branch(&mut doc, &p, &b, 0).unwrap();
    validate_invariants(&doc).unwrap();

    delete_node_only(&mut doc, &p).unwrap();
    validate_invariants(&doc).unwrap();

    delete_subtree(&mut doc, &b).unwrap();
    validate_invariants(&doc).unwrap();
}
