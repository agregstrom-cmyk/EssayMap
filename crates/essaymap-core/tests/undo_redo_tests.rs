use essaymap_core::invariants::validate_invariants;
use essaymap_core::model::MapDocument;
use essaymap_core::ops::{OpsError, copy_branch};
use essaymap_core::session::{CommandResult, DocumentSession, EditCommand};

#[test]
fn m2_undo_01_undo_and_redo_work_across_all_editing_commands() {
    let mut session = DocumentSession::new(MapDocument::new_essay("Root"));
    let mut snapshots = vec![session.document().clone()];

    let CommandResult::NodeId(a) = session
        .execute(EditCommand::AddChild {
            parent_id: "n_root".to_string(),
            text: "A".to_string(),
        })
        .unwrap()
    else {
        panic!("expected NodeId");
    };
    snapshots.push(session.document().clone());

    let CommandResult::NodeId(b) = session
        .execute(EditCommand::AddSibling {
            target_id: a.clone(),
            text: "B".to_string(),
        })
        .unwrap()
    else {
        panic!("expected NodeId");
    };
    snapshots.push(session.document().clone());

    session
        .execute(EditCommand::EditNodeText {
            node_id: b.clone(),
            new_text: "B edited".to_string(),
        })
        .unwrap();
    snapshots.push(session.document().clone());

    session
        .execute(EditCommand::ReorderSibling {
            node_id: b.clone(),
            new_index: 0,
        })
        .unwrap();
    snapshots.push(session.document().clone());

    session
        .execute(EditCommand::DemoteNode { node_id: a.clone() })
        .unwrap();
    snapshots.push(session.document().clone());

    session
        .execute(EditCommand::PromoteNode { node_id: a.clone() })
        .unwrap();
    snapshots.push(session.document().clone());

    session
        .execute(EditCommand::DisconnectBranch { node_id: a.clone() })
        .unwrap();
    snapshots.push(session.document().clone());

    session
        .execute(EditCommand::ReconnectBranch {
            detached_root_id: a.clone(),
            target_parent_id: b.clone(),
            order: 0,
        })
        .unwrap();
    snapshots.push(session.document().clone());

    let CommandResult::EdgeId(xl) = session
        .execute(EditCommand::AddCrossLink {
            source_id: a.clone(),
            target_id: "n_root".to_string(),
            label: Some("links".to_string()),
        })
        .unwrap()
    else {
        panic!("expected EdgeId");
    };
    snapshots.push(session.document().clone());

    session
        .execute(EditCommand::DeleteCrossLink { edge_id: xl })
        .unwrap();
    snapshots.push(session.document().clone());

    let clip = copy_branch(session.document(), &a).unwrap();
    session
        .execute(EditCommand::PasteBranch {
            clipboard: clip,
            target_parent_id: "n_root".to_string(),
            order: None,
        })
        .unwrap();
    snapshots.push(session.document().clone());

    // Undo every single step and verify exact equality at each point.
    for expected in snapshots.iter().rev().skip(1) {
        assert!(session.undo());
        assert_eq!(session.document(), expected);
        validate_invariants(session.document()).unwrap();
    }
    assert!(!session.can_undo());

    // Redo every single step and verify exact equality at each point.
    for expected in snapshots.iter().skip(1) {
        assert!(session.redo());
        assert_eq!(session.document(), expected);
        validate_invariants(session.document()).unwrap();
    }
    assert!(!session.can_redo());
}

#[test]
fn m2_undo_02_undo_delete_subtree_restores_nodes_edges_order_and_cross_links() {
    let mut session = DocumentSession::new(MapDocument::new_essay("Root"));
    let CommandResult::NodeId(a) = session
        .execute(EditCommand::AddChild {
            parent_id: "n_root".to_string(),
            text: "A".to_string(),
        })
        .unwrap()
    else {
        panic!();
    };
    let CommandResult::NodeId(b) = session
        .execute(EditCommand::AddChild {
            parent_id: "n_root".to_string(),
            text: "B".to_string(),
        })
        .unwrap()
    else {
        panic!();
    };
    let CommandResult::NodeId(_c) = session
        .execute(EditCommand::AddChild {
            parent_id: "n_root".to_string(),
            text: "C".to_string(),
        })
        .unwrap()
    else {
        panic!();
    };
    let CommandResult::NodeId(b1) = session
        .execute(EditCommand::AddChild {
            parent_id: b.clone(),
            text: "B1".to_string(),
        })
        .unwrap()
    else {
        panic!();
    };
    session
        .execute(EditCommand::AddCrossLink {
            source_id: b1,
            target_id: a,
            label: Some("relates".to_string()),
        })
        .unwrap();

    let before_delete = session.document().clone();
    session
        .execute(EditCommand::DeleteSubtree { node_id: b })
        .unwrap();
    assert_ne!(session.document(), &before_delete);

    assert!(session.undo());
    assert_eq!(session.document(), &before_delete);
    validate_invariants(session.document()).unwrap();
}

#[test]
fn m2_undo_03_new_edit_after_undo_clears_redo_stack() {
    let mut session = DocumentSession::new(MapDocument::new_essay("Root"));
    session
        .execute(EditCommand::AddChild {
            parent_id: "n_root".to_string(),
            text: "First".to_string(),
        })
        .unwrap();
    session
        .execute(EditCommand::AddChild {
            parent_id: "n_root".to_string(),
            text: "Second".to_string(),
        })
        .unwrap();

    assert!(session.undo());
    assert!(session.can_redo());

    session
        .execute(EditCommand::AddChild {
            parent_id: "n_root".to_string(),
            text: "Replacement".to_string(),
        })
        .unwrap();

    assert!(!session.can_redo());
    assert!(!session.redo());
    assert_eq!(session.document().nodes.len(), 3);
}

#[test]
fn m2_undo_04_supports_at_least_150_consecutive_undo_and_redo_operations() {
    let initial = MapDocument::new_essay("Root");
    let mut session = DocumentSession::new(initial.clone());

    for i in 1..=150 {
        session
            .execute(EditCommand::EditNodeText {
                node_id: "n_root".to_string(),
                new_text: format!("Revision {i}"),
            })
            .unwrap();
    }

    let final_doc = session.document().clone();
    assert!(session.undo_len() >= 150);

    for _ in 0..150 {
        assert!(session.undo());
    }
    assert_eq!(session.document(), &initial);

    for _ in 0..150 {
        assert!(session.redo());
    }
    assert_eq!(session.document(), &final_doc);
}

#[test]
fn m2_undo_05_failed_command_leaves_document_and_history_untouched() {
    let mut session = DocumentSession::new(MapDocument::new_essay("Root"));
    session
        .execute(EditCommand::AddChild {
            parent_id: "n_root".to_string(),
            text: "Arg".to_string(),
        })
        .unwrap();
    let before = session.document().clone();
    let undo_before = session.undo_len();

    let err = session
        .execute(EditCommand::DeleteSubtree {
            node_id: "n_root".to_string(),
        })
        .expect_err("deleting root must fail");
    assert_eq!(err, OpsError::CannotDeletePrimaryRoot);
    assert_eq!(session.document(), &before);
    assert_eq!(session.undo_len(), undo_before);
}

#[test]
fn m2_undo_06_separate_sessions_maintain_independent_undo_stacks() {
    let mut map1 = DocumentSession::new(MapDocument::new_essay("Essay 1"));
    let mut map2 = DocumentSession::new(MapDocument::new_essay("Essay 2"));

    map1.execute(EditCommand::AddChild {
        parent_id: "n_root".to_string(),
        text: "M1 Child".to_string(),
    })
    .unwrap();
    map2.execute(EditCommand::AddChild {
        parent_id: "n_root".to_string(),
        text: "M2 Child".to_string(),
    })
    .unwrap();

    assert!(map1.undo());
    assert_eq!(map1.document().nodes.len(), 1);
    assert_eq!(map2.document().nodes.len(), 2);
}
