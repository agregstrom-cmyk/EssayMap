use essaymap_core::invariants::validate_invariants;
use essaymap_core::model::MapDocument;
use essaymap_core::ops::{
    OpsError, add_child, add_parent, delete_node_only, delete_selected_subtrees, delete_subtree,
    demote_node, descendant_count, disconnect_branch, disconnect_selected_branches, move_branch,
    move_selected_branches, move_sibling_down, move_sibling_up, project_outline, promote_node,
    reorder_sibling,
};

#[test]
fn m2_edit_01_add_parent_wraps_attached_node_and_detached_root() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "A").unwrap();
    let _a1 = add_child(&mut doc, &a, "A1").unwrap();
    let b = add_child(&mut doc, "n_root", "B").unwrap();

    let wrapper = add_parent(&mut doc, &a, "Wrapper").unwrap();
    validate_invariants(&doc).unwrap();

    let titles: Vec<(&str, usize)> = project_outline(&doc)
        .iter()
        .map(|i| (i.text.as_str(), i.level))
        .collect();
    assert_eq!(
        titles,
        vec![("Root", 0), ("Wrapper", 1), ("A", 2), ("A1", 3), ("B", 1),]
    );
    assert!(!wrapper.is_empty());

    // Wrapping a detached root replaces it in detachedRootIds.
    disconnect_branch(&mut doc, &b).unwrap();
    let det_parent = add_parent(&mut doc, &b, "Detached Parent").unwrap();
    validate_invariants(&doc).unwrap();
    assert!(doc.detached_root_ids.contains(&det_parent));
    assert!(!doc.detached_root_ids.contains(&b));

    // Primary root cannot be given a parent.
    assert_eq!(
        add_parent(&mut doc, "n_root", "Illegal"),
        Err(OpsError::CannotAddParentToPrimaryRoot)
    );
}

#[test]
fn m2_edit_02_reorder_sibling_moves_up_down_and_reindexes_contiguously() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "A").unwrap();
    let b = add_child(&mut doc, "n_root", "B").unwrap();
    let c = add_child(&mut doc, "n_root", "C").unwrap();

    move_sibling_up(&mut doc, &b).unwrap();
    validate_invariants(&doc).unwrap();
    let order1: Vec<&str> = project_outline(&doc)
        .iter()
        .skip(1)
        .map(|i| i.text.as_str())
        .collect();
    assert_eq!(order1, vec!["B", "A", "C"]);

    // Boundary no-op: moving first sibling up stays valid.
    move_sibling_up(&mut doc, &b).unwrap();
    validate_invariants(&doc).unwrap();

    reorder_sibling(&mut doc, &b, 2).unwrap();
    validate_invariants(&doc).unwrap();
    let order2: Vec<&str> = project_outline(&doc)
        .iter()
        .skip(1)
        .map(|i| i.text.as_str())
        .collect();
    assert_eq!(order2, vec!["A", "C", "B"]);

    move_sibling_down(&mut doc, &a).unwrap();
    validate_invariants(&doc).unwrap();
    let order3: Vec<&str> = project_outline(&doc)
        .iter()
        .skip(1)
        .map(|i| i.text.as_str())
        .collect();
    assert_eq!(order3, vec!["C", "A", "B"]);
    assert!(!c.is_empty());
}

#[test]
fn m2_edit_03_promote_node_moves_subtree_up_one_level_after_former_parent() {
    let mut doc = MapDocument::new_essay("Root");
    let arg1 = add_child(&mut doc, "n_root", "Arg 1").unwrap();
    let p1 = add_child(&mut doc, &arg1, "Point 1").unwrap();
    let _ev1 = add_child(&mut doc, &p1, "Evidence 1").unwrap();
    let _arg2 = add_child(&mut doc, "n_root", "Arg 2").unwrap();

    promote_node(&mut doc, &p1).unwrap();
    validate_invariants(&doc).unwrap();

    let outline: Vec<(&str, usize)> = project_outline(&doc)
        .iter()
        .map(|i| (i.text.as_str(), i.level))
        .collect();
    assert_eq!(
        outline,
        vec![
            ("Root", 0),
            ("Arg 1", 1),
            ("Point 1", 1),
            ("Evidence 1", 2),
            ("Arg 2", 1),
        ]
    );

    assert!(matches!(
        promote_node(&mut doc, &arg1),
        Err(OpsError::CannotPromote(_))
    ));
    assert!(matches!(
        promote_node(&mut doc, "n_root"),
        Err(OpsError::CannotPromote(_))
    ));
}

#[test]
fn m2_edit_04_demote_node_makes_subtree_last_child_of_previous_sibling() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "A").unwrap();
    let _a1 = add_child(&mut doc, &a, "A1").unwrap();
    let b = add_child(&mut doc, "n_root", "B").unwrap();
    let _b1 = add_child(&mut doc, &b, "B1").unwrap();

    demote_node(&mut doc, &b).unwrap();
    validate_invariants(&doc).unwrap();

    let outline: Vec<(&str, usize)> = project_outline(&doc)
        .iter()
        .map(|i| (i.text.as_str(), i.level))
        .collect();
    assert_eq!(
        outline,
        vec![("Root", 0), ("A", 1), ("A1", 2), ("B", 2), ("B1", 3),]
    );

    assert!(matches!(
        demote_node(&mut doc, &a),
        Err(OpsError::CannotDemoteFirstSibling(_))
    ));
}

#[test]
fn m2_edit_05_move_branch_reparents_subtree_and_prevents_cycles() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "A").unwrap();
    let a1 = add_child(&mut doc, &a, "A1").unwrap();
    let a2 = add_child(&mut doc, &a1, "A2").unwrap();
    let b = add_child(&mut doc, "n_root", "B").unwrap();

    assert!(matches!(
        move_branch(&mut doc, &a, &a2, 0),
        Err(OpsError::CyclePrevented { .. })
    ));
    assert!(matches!(
        move_branch(&mut doc, &a, &a, 0),
        Err(OpsError::CyclePrevented { .. })
    ));
    assert_eq!(
        move_branch(&mut doc, "n_root", &b, 0),
        Err(OpsError::CannotMovePrimaryRoot)
    );

    move_branch(&mut doc, &a, &b, 0).unwrap();
    validate_invariants(&doc).unwrap();

    let outline: Vec<(&str, usize)> = project_outline(&doc)
        .iter()
        .map(|i| (i.text.as_str(), i.level))
        .collect();
    assert_eq!(
        outline,
        vec![("Root", 0), ("B", 1), ("A", 2), ("A1", 3), ("A2", 4)]
    );
}

#[test]
fn m2_edit_06_delete_subtree_removes_descendants_and_counts_descendants_accurately() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "A").unwrap();
    let a1 = add_child(&mut doc, &a, "A1").unwrap();
    let _a2 = add_child(&mut doc, &a, "A2").unwrap();
    let _a1a = add_child(&mut doc, &a1, "A1a").unwrap();
    let _b = add_child(&mut doc, "n_root", "B").unwrap();

    assert_eq!(descendant_count(&doc, &a).unwrap(), 3);
    assert_eq!(descendant_count(&doc, &_a1a).unwrap(), 0);
    assert_eq!(
        delete_subtree(&mut doc, "n_root"),
        Err(OpsError::CannotDeletePrimaryRoot)
    );

    let removed = delete_subtree(&mut doc, &a).unwrap();
    assert_eq!(removed, 4);
    validate_invariants(&doc).unwrap();

    let outline: Vec<&str> = project_outline(&doc)
        .iter()
        .map(|i| i.text.as_str())
        .collect();
    assert_eq!(outline, vec!["Root", "B"]);
}

#[test]
fn m2_edit_07_delete_node_only_reconnects_children_to_parent_or_detached_roots() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "A").unwrap();
    let _a1 = add_child(&mut doc, &a, "A1").unwrap();
    let _a2 = add_child(&mut doc, &a, "A2").unwrap();
    let b = add_child(&mut doc, "n_root", "B").unwrap();

    delete_node_only(&mut doc, &a).unwrap();
    validate_invariants(&doc).unwrap();

    let outline: Vec<(&str, usize)> = project_outline(&doc)
        .iter()
        .map(|i| (i.text.as_str(), i.level))
        .collect();
    assert_eq!(outline, vec![("Root", 0), ("A1", 1), ("A2", 1), ("B", 1)]);

    // Deleting a detached root only turns its children into detached roots (§7.5).
    let d1 = add_child(&mut doc, &b, "D1").unwrap();
    let d2 = add_child(&mut doc, &b, "D2").unwrap();
    disconnect_branch(&mut doc, &b).unwrap();
    delete_node_only(&mut doc, &b).unwrap();
    validate_invariants(&doc).unwrap();
    assert!(doc.detached_root_ids.contains(&d1));
    assert!(doc.detached_root_ids.contains(&d2));
    assert!(!doc.detached_root_ids.contains(&b));
}

#[test]
fn m2_edit_08_multi_select_operations_deduplicate_nested_descendants() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "A").unwrap();
    let a1 = add_child(&mut doc, &a, "A1").unwrap();
    let b = add_child(&mut doc, "n_root", "B").unwrap();
    let c = add_child(&mut doc, "n_root", "C").unwrap();

    // Selecting both A and its child A1 for move should move A cleanly under C.
    move_selected_branches(&mut doc, &[&a, &a1], &c).unwrap();
    validate_invariants(&doc).unwrap();
    assert_eq!(descendant_count(&doc, &c).unwrap(), 2);

    // Disconnect both A and A1 (redundant child) without error.
    disconnect_selected_branches(&mut doc, &[&a, &a1]).unwrap();
    validate_invariants(&doc).unwrap();
    assert!(doc.detached_root_ids.contains(&a));
    assert!(!doc.detached_root_ids.contains(&a1));

    // Delete A and A1 together + B cleanly.
    let deleted = delete_selected_subtrees(&mut doc, &[&a, &a1, &b]).unwrap();
    assert_eq!(deleted, 3);
    validate_invariants(&doc).unwrap();
}
