use essaymap_core::invariants::validate_invariants;
use essaymap_core::model::{Edge, MapDocument};
use essaymap_core::ops::{
    OpsError, add_child, add_cross_link, copy_branch, cut_branch, delete_cross_link,
    delete_subtree, disconnect_branch, duplicate_branch, edit_cross_link_label, paste_branch,
    project_outline, reconnect_branch,
};
use essaymap_core::package::{SaveOptions, load_package, save_package};
use tempfile::tempdir;

#[test]
fn m2_br_01_disconnect_branch_persists_detached_subtree_across_save_and_reload() {
    let mut doc = MapDocument::new_essay("Essay Question");
    let a = add_child(&mut doc, "n_root", "Detached Idea").unwrap();
    let a1 = add_child(&mut doc, &a, "Supporting Point").unwrap();
    let _b = add_child(&mut doc, "n_root", "Kept Argument").unwrap();

    disconnect_branch(&mut doc, &a).unwrap();
    validate_invariants(&doc).unwrap();
    assert_eq!(doc.detached_root_ids, vec![a.clone()]);

    let dir = tempdir().unwrap();
    let path = dir.path().join("detached.essaymap");
    save_package(&doc, &path, &SaveOptions::default()).unwrap();
    let loaded = load_package(&path).unwrap();
    validate_invariants(&loaded.document).unwrap();

    assert_eq!(loaded.document.detached_root_ids, vec![a.clone()]);
    assert!(loaded.document.nodes.iter().any(|n| n.id == a1));
}

#[test]
fn m2_br_02_reconnect_branch_attaches_to_target_and_blocks_cycles() {
    let mut doc = MapDocument::new_essay("Essay Question");
    let a = add_child(&mut doc, "n_root", "Branch A").unwrap();
    let a1 = add_child(&mut doc, &a, "Child A1").unwrap();
    let b = add_child(&mut doc, "n_root", "Branch B").unwrap();

    disconnect_branch(&mut doc, &a).unwrap();

    assert!(matches!(
        reconnect_branch(&mut doc, &a, &a1, 0),
        Err(OpsError::CyclePrevented { .. })
    ));
    assert!(matches!(
        reconnect_branch(&mut doc, &a, &a, 0),
        Err(OpsError::CyclePrevented { .. })
    ));

    reconnect_branch(&mut doc, &a, &b, 0).unwrap();
    validate_invariants(&doc).unwrap();
    assert!(doc.detached_root_ids.is_empty());

    let items = project_outline(&doc);
    let outline: Vec<(&str, usize, bool)> = items
        .iter()
        .map(|i| (i.text.as_str(), i.level, i.is_detached))
        .collect();
    assert_eq!(
        outline,
        vec![
            ("Essay Question", 0, false),
            ("Branch B", 1, false),
            ("Branch A", 2, false),
            ("Child A1", 3, false),
        ]
    );
}

#[test]
fn m2_br_03_outline_projection_exposes_detached_branches_with_detached_flag() {
    let mut doc = MapDocument::new_essay("Root");
    let main_arg = add_child(&mut doc, "n_root", "Main Arg").unwrap();
    let d1 = add_child(&mut doc, "n_root", "Unlinked 1").unwrap();
    let _d1a = add_child(&mut doc, &d1, "Unlinked 1a").unwrap();
    let d2 = add_child(&mut doc, "n_root", "Unlinked 2").unwrap();

    disconnect_branch(&mut doc, &d1).unwrap();
    disconnect_branch(&mut doc, &d2).unwrap();
    validate_invariants(&doc).unwrap();

    let items = project_outline(&doc);
    let outline: Vec<(&str, usize, usize, usize, bool)> = items
        .iter()
        .map(|i| {
            (
                i.text.as_str(),
                i.level,
                i.sibling_position,
                i.sibling_count,
                i.is_detached,
            )
        })
        .collect();

    assert_eq!(
        outline,
        vec![
            ("Root", 0, 1, 1, false),
            ("Main Arg", 1, 1, 1, false),
            ("Unlinked 1", 0, 1, 2, true),
            ("Unlinked 1a", 1, 1, 1, true),
            ("Unlinked 2", 0, 2, 2, true),
        ]
    );
    assert!(!main_arg.is_empty());
}

#[test]
fn m2_br_04_cross_link_crud_does_not_affect_hierarchy_or_outline() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "A").unwrap();
    let b = add_child(&mut doc, "n_root", "B").unwrap();
    let outline_before = project_outline(&doc);

    assert_eq!(
        add_cross_link(&mut doc, &a, &a, None),
        Err(OpsError::SelfCrossLink(a.clone()))
    );

    let xl_id = add_cross_link(&mut doc, &a, &b, Some("contrasts with".to_string())).unwrap();
    validate_invariants(&doc).unwrap();
    assert_eq!(project_outline(&doc), outline_before);

    edit_cross_link_label(&mut doc, &xl_id, Some("supports".to_string())).unwrap();
    let label = doc.edges.iter().find_map(|e| match e {
        Edge::CrossLink { id, label, .. } if id == &xl_id => label.clone(),
        _ => None,
    });
    assert_eq!(label.as_deref(), Some("supports"));

    delete_cross_link(&mut doc, &xl_id).unwrap();
    validate_invariants(&doc).unwrap();
    assert!(
        !doc.edges
            .iter()
            .any(|e| matches!(e, Edge::CrossLink { id, .. } if id == &xl_id))
    );
}

#[test]
fn m2_br_05_copy_and_paste_branch_assigns_new_ids_and_omits_external_cross_links() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "A").unwrap();
    let a1 = add_child(&mut doc, &a, "A1").unwrap();
    let a2 = add_child(&mut doc, &a, "A2").unwrap();
    let b = add_child(&mut doc, "n_root", "B").unwrap();

    // Internal cross-link inside A's subtree AND external cross-link to Root.
    add_cross_link(&mut doc, &a1, &a2, Some("internal".to_string())).unwrap();
    add_cross_link(&mut doc, &a1, "n_root", Some("external".to_string())).unwrap();

    let clip = copy_branch(&doc, &a).unwrap();
    let pasted_root = paste_branch(&mut doc, &clip, &b, None).unwrap();
    validate_invariants(&doc).unwrap();

    assert_ne!(pasted_root, a);
    let pasted_cross_links: Vec<&Edge> = doc
        .edges
        .iter()
        .filter(|e| matches!(e, Edge::CrossLink { .. }))
        .collect();
    // Original internal + original external + 1 cloned internal (external NOT copied!).
    assert_eq!(pasted_cross_links.len(), 3);
    assert_eq!(
        pasted_cross_links
            .iter()
            .filter(|e| matches!(e, Edge::CrossLink { label: Some(l), .. } if l == "external"))
            .count(),
        1
    );
}

#[test]
fn m2_br_06_duplicate_branch_inserts_clone_after_source_sibling() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "A").unwrap();
    let _a1 = add_child(&mut doc, &a, "A1").unwrap();
    let _b = add_child(&mut doc, "n_root", "B").unwrap();

    let dup_a = duplicate_branch(&mut doc, &a).unwrap();
    validate_invariants(&doc).unwrap();
    assert_ne!(dup_a, a);

    let items = project_outline(&doc);
    let outline: Vec<(&str, usize)> = items.iter().map(|i| (i.text.as_str(), i.level)).collect();
    assert_eq!(
        outline,
        vec![
            ("Root", 0),
            ("A", 1),
            ("A1", 2),
            ("A", 1),
            ("A1", 2),
            ("B", 1),
        ]
    );

    // Duplicating a detached branch appends a new detached root.
    disconnect_branch(&mut doc, &dup_a).unwrap();
    let dup_det = duplicate_branch(&mut doc, &dup_a).unwrap();
    validate_invariants(&doc).unwrap();
    assert_eq!(doc.detached_root_ids.len(), 2);
    assert!(doc.detached_root_ids.contains(&dup_det));
}

#[test]
fn m2_br_07_cut_branch_returns_clipboard_payload_and_removes_source() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "Cut Me").unwrap();
    let _a1 = add_child(&mut doc, &a, "Child").unwrap();
    let b = add_child(&mut doc, "n_root", "Dest").unwrap();

    let clip = cut_branch(&mut doc, &a).unwrap();
    validate_invariants(&doc).unwrap();
    assert!(!doc.nodes.iter().any(|n| n.id == a));

    let pasted = paste_branch(&mut doc, &clip, &b, None).unwrap();
    validate_invariants(&doc).unwrap();
    assert_ne!(pasted, a);

    let items = project_outline(&doc);
    let outline: Vec<(&str, usize)> = items.iter().map(|i| (i.text.as_str(), i.level)).collect();
    assert_eq!(
        outline,
        vec![("Root", 0), ("Dest", 1), ("Cut Me", 2), ("Child", 3)]
    );
}

#[test]
fn m2_br_08_delete_subtree_prunes_incident_cross_links_cleanly() {
    let mut doc = MapDocument::new_essay("Root");
    let a = add_child(&mut doc, "n_root", "A").unwrap();
    let a1 = add_child(&mut doc, &a, "A1").unwrap();
    let b = add_child(&mut doc, "n_root", "B").unwrap();

    add_cross_link(&mut doc, &a1, &b, Some("out".to_string())).unwrap();
    add_cross_link(&mut doc, &b, &a, Some("in".to_string())).unwrap();

    delete_subtree(&mut doc, &a).unwrap();
    validate_invariants(&doc).unwrap();
    assert!(
        !doc.edges
            .iter()
            .any(|e| matches!(e, Edge::CrossLink { .. }))
    );
}
