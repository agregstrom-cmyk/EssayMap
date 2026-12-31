use essaymap_core::invariants::validate_invariants;
use essaymap_core::layout::{
    LayoutConfig, RadialSide, compute_radial_layout, move_node_position, reapply_automatic_layout,
    resolve_manual_collisions, set_node_collapsed,
};
use essaymap_core::model::{LayoutMode, MapDocument, Position, ViewState};
use essaymap_core::ops::{add_child, disconnect_branch, project_outline};
use essaymap_core::session::{DocumentSession, EditCommand};
use serde_json::Map;

fn assert_no_overlaps(layout: &essaymap_core::layout::RadialLayout, context: &str) {
    for i in 0..layout.nodes.len() {
        for j in (i + 1)..layout.nodes.len() {
            let a = &layout.nodes[i];
            let b = &layout.nodes[j];
            assert!(
                !a.bounds.intersects(&b.bounds, 0.0),
                "{context}: nodes '{}' ({:?}) and '{}' ({:?}) overlap",
                a.node_id,
                a.bounds,
                b.node_id,
                b.bounds
            );
        }
    }
}

#[test]
fn m3_lay_01_primary_root_is_anchored_at_origin_and_children_balance_left_and_right() {
    let mut doc = MapDocument::new_essay("Central Essay Question");
    let mut l1_ids = Vec::new();
    for i in 0..6 {
        let branch = add_child(&mut doc, "n_root", format!("Main Argument {i}")).unwrap();
        for j in 0..=(i % 3) {
            add_child(&mut doc, &branch, format!("Point {i}.{j}")).unwrap();
        }
        l1_ids.push(branch);
    }

    let layout = compute_radial_layout(&doc, &LayoutConfig::default());
    let root = layout.node("n_root").expect("root must be laid out");
    assert_eq!(root.position, Position { x: 0.0, y: 0.0 });
    assert_eq!(root.side, RadialSide::Root);

    let right_count = l1_ids
        .iter()
        .filter(|id| {
            let n = layout.node(id).unwrap();
            n.side == RadialSide::Right && n.position.x > 0.0
        })
        .count();
    let left_count = l1_ids
        .iter()
        .filter(|id| {
            let n = layout.node(id).unwrap();
            n.side == RadialSide::Left && n.position.x < 0.0
        })
        .count();

    assert!(
        right_count >= 2 && left_count >= 2,
        "must balance both sides: R={right_count}, L={left_count}"
    );
    assert_eq!(right_count + left_count, 6);

    // Every child must sit further outward than its parent on its radial side.
    for edge in &doc.edges {
        if let essaymap_core::model::Edge::Child { source, target, .. } = edge
            && source != "n_root"
        {
            let parent = layout.node(source).unwrap();
            let child = layout.node(target).unwrap();
            if parent.side == RadialSide::Right {
                assert!(child.position.x > parent.position.x);
            } else if parent.side == RadialSide::Left {
                assert!(child.position.x < parent.position.x);
            }
        }
    }
}

#[test]
fn m3_lay_02_automatic_layout_produces_zero_node_bounding_box_overlaps() {
    let mut doc = MapDocument::new_essay("Does remote learning widen educational inequality?");
    for i in 0..5 {
        let arg = add_child(
            &mut doc,
            "n_root",
            format!("Main argument number {i} with detailed wording"),
        )
        .unwrap();
        for j in 0..3 {
            let pt = add_child(&mut doc, &arg, format!("Paragraph point {i}.{j}")).unwrap();
            for k in 0..2 {
                add_child(&mut doc, &pt, format!("Evidence citation {i}.{j}.{k}")).unwrap();
            }
        }
    }
    assert!(doc.nodes.len() >= 50);

    let layout = compute_radial_layout(&doc, &LayoutConfig::default());
    assert_eq!(layout.nodes.len(), doc.nodes.len());
    assert_no_overlaps(&layout, "50-node radial auto-layout");
}

#[test]
fn m3_lay_03_collapsed_nodes_hide_descendants_from_visible_layout_without_altering_document() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "Branch A").unwrap();
    let a1 = add_child(&mut doc, &a, "A1").unwrap();
    let _a1a = add_child(&mut doc, &a1, "A1a").unwrap();
    let _a2 = add_child(&mut doc, &a, "A2").unwrap();
    let _b = add_child(&mut doc, "n_root", "Branch B").unwrap();

    let outline_before = project_outline(&doc);
    set_node_collapsed(&mut doc, &a, true).unwrap();

    let layout = compute_radial_layout(&doc, &LayoutConfig::default());
    assert_eq!(
        layout.nodes.len(),
        3,
        "only Root, Branch A, and Branch B should be visible"
    );
    assert!(layout.node(&a1).is_none());
    assert_eq!(layout.node(&a).unwrap().hidden_descendant_count, 3);
    assert_eq!(project_outline(&doc), outline_before);
    assert_no_overlaps(&layout, "collapsed layout");
}

#[test]
fn m3_lay_04_detached_branches_lay_out_independently_without_overlapping_main_tree() {
    let mut doc = MapDocument::new_essay("Root");
    let _main1 = add_child(&mut doc, "n_root", "Main 1").unwrap();
    let _main2 = add_child(&mut doc, "n_root", "Main 2").unwrap();
    let d1 = add_child(&mut doc, "n_root", "Detached 1").unwrap();
    let d1a = add_child(&mut doc, &d1, "Detached 1a").unwrap();
    let d2 = add_child(&mut doc, "n_root", "Detached 2").unwrap();
    disconnect_branch(&mut doc, &d1).unwrap();
    disconnect_branch(&mut doc, &d2).unwrap();

    let layout = compute_radial_layout(&doc, &LayoutConfig::default());
    assert_eq!(layout.nodes.len(), doc.nodes.len());
    assert!(layout.node(&d1).unwrap().is_detached);
    assert!(layout.node(&d1a).unwrap().is_detached);
    assert!(layout.node(&d2).unwrap().is_detached);
    assert_no_overlaps(&layout, "main tree + detached branches");
}

#[test]
fn m3_lay_05_rigid_subtree_drag_translates_node_and_all_descendants_together() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "Branch A").unwrap();
    let a1 = add_child(&mut doc, &a, "Child A1").unwrap();
    let a2 = add_child(&mut doc, &a1, "Grandchild A2").unwrap();
    let cfg = LayoutConfig::default();

    let before = compute_radial_layout(&doc, &cfg);
    let a_before = before.node(&a).unwrap().position.clone();
    let a1_before = before.node(&a1).unwrap().position.clone();
    let a2_before = before.node(&a2).unwrap().position.clone();
    let edges_before = doc.edges.clone();

    move_node_position(&mut doc, &a, 120.0, -45.0, &cfg).unwrap();
    validate_invariants(&doc).unwrap();
    assert_eq!(doc.edges, edges_before);

    let after = compute_radial_layout(&doc, &cfg);
    let a_after = after.node(&a).unwrap();
    let a1_after = after.node(&a1).unwrap();
    let a2_after = after.node(&a2).unwrap();

    assert_eq!(a_after.layout_mode, LayoutMode::Manual);
    assert!((a_after.position.x - (a_before.x + 120.0)).abs() < 1e-6);
    assert!((a_after.position.y - (a_before.y - 45.0)).abs() < 1e-6);
    assert!((a1_after.position.x - (a1_before.x + 120.0)).abs() < 1e-6);
    assert!((a1_after.position.y - (a1_before.y - 45.0)).abs() < 1e-6);
    assert!((a2_after.position.x - (a2_before.x + 120.0)).abs() < 1e-6);
    assert!((a2_after.position.y - (a2_before.y - 45.0)).abs() < 1e-6);
}

#[test]
fn m3_lay_06_sibling_placement_nudges_overlapping_manual_subtrees() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "Branch A").unwrap();
    let b = add_child(&mut doc, "n_root", "Branch B").unwrap();
    let b1 = add_child(&mut doc, &b, "Branch B Child").unwrap();
    let far_manual = add_child(&mut doc, "n_root", "Far Manual").unwrap();
    let cfg = LayoutConfig::default();

    // Put far_manual well away from everything so it should remain untouched.
    move_node_position(&mut doc, &far_manual, 600.0, 500.0, &cfg).unwrap();
    let far_pos_before = doc
        .nodes
        .iter()
        .find(|n| n.id == far_manual)
        .unwrap()
        .position
        .clone();

    // Drag B right on top of A's position so B collides with automatic node A.
    let layout_pre = compute_radial_layout(&doc, &cfg);
    let a_pos = layout_pre.node(&a).unwrap().position.clone();
    let b_pos = layout_pre.node(&b).unwrap().position.clone();
    move_node_position(&mut doc, &b, a_pos.x - b_pos.x, a_pos.y - b_pos.y, &cfg).unwrap();

    // Add a new sibling and resolve manual collisions.
    let _c = add_child(&mut doc, "n_root", "New Sibling C").unwrap();
    let nudged = resolve_manual_collisions(&mut doc, &cfg);
    assert!(nudged >= 1, "colliding manual subtree must be nudged");

    let final_layout = compute_radial_layout(&doc, &cfg);
    assert_no_overlaps(&final_layout, "post-nudge layout");
    assert!(final_layout.node(&b1).is_some());

    let far_pos_after = doc
        .nodes
        .iter()
        .find(|n| n.id == far_manual)
        .unwrap()
        .position
        .clone();
    assert_eq!(
        far_pos_before, far_pos_after,
        "non-colliding manual node must stay untouched"
    );
}

#[test]
fn m3_lay_07_reapply_automatic_layout_clears_manual_positions_without_changing_hierarchy() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "A").unwrap();
    let _a1 = add_child(&mut doc, &a, "A1").unwrap();
    let cfg = LayoutConfig::default();
    move_node_position(&mut doc, &a, 200.0, 150.0, &cfg).unwrap();

    let mut session = DocumentSession::new(doc);
    let before = session.document().clone();
    let edges_before = before.edges.clone();

    session
        .execute(EditCommand::ReapplyAutomaticLayout)
        .unwrap();
    validate_invariants(session.document()).unwrap();
    assert_eq!(session.document().edges, edges_before);
    for node in &session.document().nodes {
        assert_eq!(node.position, None);
        assert_eq!(node.layout_mode, Some(LayoutMode::Automatic));
    }

    assert!(session.undo());
    assert_eq!(session.document(), &before);

    // Direct helper check as well.
    let mut direct = before;
    reapply_automatic_layout(&mut direct);
    assert!(direct.nodes.iter().all(|n| n.position.is_none()));
}

#[test]
fn m3_lay_08_layout_is_deterministic_and_independent_of_viewport_state() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "A").unwrap();
    add_child(&mut doc, &a, "A1").unwrap();
    add_child(&mut doc, "n_root", "B").unwrap();
    let cfg = LayoutConfig::default();

    doc.view = Some(ViewState {
        zoom: Some(0.5),
        viewport: Some(Position {
            x: -300.0,
            y: 120.0,
        }),
        collapsed_node_ids: Some(vec![]),
        extra: Map::new(),
    });
    let layout_1 = compute_radial_layout(&doc, &cfg);

    doc.view = Some(ViewState {
        zoom: Some(2.4),
        viewport: Some(Position {
            x: 999.0,
            y: -450.0,
        }),
        collapsed_node_ids: Some(vec![]),
        extra: Map::new(),
    });
    let layout_2 = compute_radial_layout(&doc, &cfg);

    assert_eq!(layout_1, layout_2);
}
