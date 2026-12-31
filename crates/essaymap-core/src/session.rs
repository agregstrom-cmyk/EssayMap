//! Transactional document editing session with 100+ step undo/redo (M2 TDD stub).

use crate::model::MapDocument;
use crate::ops::{ClipboardBranch, OpsError};

pub const DEFAULT_MAX_HISTORY: usize = 200;

#[derive(Debug, Clone, PartialEq)]
pub enum EditCommand {
    AddChild {
        parent_id: String,
        text: String,
    },
    AddSibling {
        target_id: String,
        text: String,
    },
    AddParent {
        target_id: String,
        text: String,
    },
    EditNodeText {
        node_id: String,
        new_text: String,
    },
    ReorderSibling {
        node_id: String,
        new_index: usize,
    },
    PromoteNode {
        node_id: String,
    },
    DemoteNode {
        node_id: String,
    },
    MoveBranch {
        node_id: String,
        new_parent_id: String,
        new_order: usize,
    },
    DeleteSubtree {
        node_id: String,
    },
    DeleteNodeOnly {
        node_id: String,
    },
    DisconnectBranch {
        node_id: String,
    },
    ReconnectBranch {
        detached_root_id: String,
        target_parent_id: String,
        order: usize,
    },
    AddCrossLink {
        source_id: String,
        target_id: String,
        label: Option<String>,
    },
    EditCrossLinkLabel {
        edge_id: String,
        label: Option<String>,
    },
    DeleteCrossLink {
        edge_id: String,
    },
    PasteBranch {
        clipboard: ClipboardBranch,
        target_parent_id: String,
        order: Option<usize>,
    },
    DuplicateBranch {
        node_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandResult {
    None,
    NodeId(String),
    EdgeId(String),
    DeletedCount(usize),
}

#[derive(Debug, Clone)]
pub struct DocumentSession {
    current: MapDocument,
}

impl DocumentSession {
    pub fn new(doc: MapDocument) -> Self {
        Self { current: doc }
    }

    pub fn document(&self) -> &MapDocument {
        &self.current
    }

    pub fn execute(&mut self, _cmd: EditCommand) -> Result<CommandResult, OpsError> {
        todo!("M2 TDD: implement DocumentSession::execute after Red-phase verification")
    }

    pub fn undo(&mut self) -> bool {
        todo!("M2 TDD: implement DocumentSession::undo after Red-phase verification")
    }

    pub fn redo(&mut self) -> bool {
        todo!("M2 TDD: implement DocumentSession::redo after Red-phase verification")
    }

    pub fn can_undo(&self) -> bool {
        todo!("M2 TDD: implement DocumentSession::can_undo after Red-phase verification")
    }

    pub fn can_redo(&self) -> bool {
        todo!("M2 TDD: implement DocumentSession::can_redo after Red-phase verification")
    }

    pub fn undo_len(&self) -> usize {
        todo!("M2 TDD: implement DocumentSession::undo_len after Red-phase verification")
    }

    pub fn redo_len(&self) -> usize {
        todo!("M2 TDD: implement DocumentSession::redo_len after Red-phase verification")
    }
}
