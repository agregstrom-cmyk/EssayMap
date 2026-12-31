//! Transactional document editing session with 100+ step undo/redo.

use std::collections::VecDeque;

use crate::invariants::validate_invariants;
use crate::layout::{LayoutConfig, move_node_position, reapply_automatic_layout};
use crate::model::{MapDocument, NodeStyle};
use crate::ops::{
    ClipboardBranch, OpsError, add_child, add_cross_link, add_parent, add_sibling,
    delete_cross_link, delete_node_only, delete_subtree, demote_node, disconnect_branch,
    duplicate_branch, edit_cross_link_label, edit_node_text, move_branch, paste_branch,
    promote_node, reconnect_branch, reorder_sibling,
};
use crate::rich_content::{
    add_node_tag, remove_node_attachment, remove_node_tag, set_node_icon, set_node_style,
};
use crate::search::{SearchOptions, replace_in_document};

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
    MoveNodePosition {
        node_id: String,
        dx: f64,
        dy: f64,
    },
    ReapplyAutomaticLayout,
    SetNodeStyle {
        node_id: String,
        style: NodeStyle,
    },
    SetNodeIcon {
        node_id: String,
        icon: Option<String>,
    },
    AddNodeTag {
        node_id: String,
        tag: String,
    },
    RemoveNodeTag {
        node_id: String,
        tag: String,
    },
    RemoveNodeAttachment {
        node_id: String,
        attachment_id: String,
    },
    ReplaceInDocument {
        query: String,
        replacement: String,
        options: SearchOptions,
        target_node_id: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandResult {
    None,
    NodeId(String),
    EdgeId(String),
    DeletedCount(usize),
    ReplacedCount(usize),
}

#[derive(Debug, Clone)]
pub struct DocumentSession {
    current: MapDocument,
    undo_stack: VecDeque<MapDocument>,
    redo_stack: Vec<MapDocument>,
    max_history: usize,
}

impl DocumentSession {
    pub fn new(doc: MapDocument) -> Self {
        Self::with_max_history(doc, DEFAULT_MAX_HISTORY)
    }

    pub fn with_max_history(doc: MapDocument, max_history: usize) -> Self {
        Self {
            current: doc,
            undo_stack: VecDeque::new(),
            redo_stack: Vec::new(),
            max_history: max_history.max(100),
        }
    }

    pub fn document(&self) -> &MapDocument {
        &self.current
    }

    pub fn execute(&mut self, cmd: EditCommand) -> Result<CommandResult, OpsError> {
        let mut working = self.current.clone();
        let result = match cmd {
            EditCommand::AddChild { parent_id, text } => {
                CommandResult::NodeId(add_child(&mut working, &parent_id, text)?)
            }
            EditCommand::AddSibling { target_id, text } => {
                CommandResult::NodeId(add_sibling(&mut working, &target_id, text)?)
            }
            EditCommand::AddParent { target_id, text } => {
                CommandResult::NodeId(add_parent(&mut working, &target_id, text)?)
            }
            EditCommand::EditNodeText { node_id, new_text } => {
                edit_node_text(&mut working, &node_id, new_text)?;
                CommandResult::None
            }
            EditCommand::ReorderSibling { node_id, new_index } => {
                reorder_sibling(&mut working, &node_id, new_index)?;
                CommandResult::None
            }
            EditCommand::PromoteNode { node_id } => {
                promote_node(&mut working, &node_id)?;
                CommandResult::None
            }
            EditCommand::DemoteNode { node_id } => {
                demote_node(&mut working, &node_id)?;
                CommandResult::None
            }
            EditCommand::MoveBranch {
                node_id,
                new_parent_id,
                new_order,
            } => {
                move_branch(&mut working, &node_id, &new_parent_id, new_order)?;
                CommandResult::None
            }
            EditCommand::DeleteSubtree { node_id } => {
                CommandResult::DeletedCount(delete_subtree(&mut working, &node_id)?)
            }
            EditCommand::DeleteNodeOnly { node_id } => {
                delete_node_only(&mut working, &node_id)?;
                CommandResult::None
            }
            EditCommand::DisconnectBranch { node_id } => {
                disconnect_branch(&mut working, &node_id)?;
                CommandResult::None
            }
            EditCommand::ReconnectBranch {
                detached_root_id,
                target_parent_id,
                order,
            } => {
                reconnect_branch(&mut working, &detached_root_id, &target_parent_id, order)?;
                CommandResult::None
            }
            EditCommand::AddCrossLink {
                source_id,
                target_id,
                label,
            } => {
                CommandResult::EdgeId(add_cross_link(&mut working, &source_id, &target_id, label)?)
            }
            EditCommand::EditCrossLinkLabel { edge_id, label } => {
                edit_cross_link_label(&mut working, &edge_id, label)?;
                CommandResult::None
            }
            EditCommand::DeleteCrossLink { edge_id } => {
                delete_cross_link(&mut working, &edge_id)?;
                CommandResult::None
            }
            EditCommand::PasteBranch {
                clipboard,
                target_parent_id,
                order,
            } => CommandResult::NodeId(paste_branch(
                &mut working,
                &clipboard,
                &target_parent_id,
                order,
            )?),
            EditCommand::DuplicateBranch { node_id } => {
                CommandResult::NodeId(duplicate_branch(&mut working, &node_id)?)
            }
            EditCommand::MoveNodePosition { node_id, dx, dy } => {
                move_node_position(&mut working, &node_id, dx, dy, &LayoutConfig::default())?;
                CommandResult::None
            }
            EditCommand::ReapplyAutomaticLayout => {
                reapply_automatic_layout(&mut working);
                CommandResult::None
            }
            EditCommand::SetNodeStyle { node_id, style } => {
                set_node_style(&mut working, &node_id, style)?;
                CommandResult::None
            }
            EditCommand::SetNodeIcon { node_id, icon } => {
                set_node_icon(&mut working, &node_id, icon.as_deref())?;
                CommandResult::None
            }
            EditCommand::AddNodeTag { node_id, tag } => {
                add_node_tag(&mut working, &node_id, tag)?;
                CommandResult::None
            }
            EditCommand::RemoveNodeTag { node_id, tag } => {
                remove_node_tag(&mut working, &node_id, &tag)?;
                CommandResult::None
            }
            EditCommand::RemoveNodeAttachment {
                node_id,
                attachment_id,
            } => {
                remove_node_attachment(&mut working, &node_id, &attachment_id)?;
                CommandResult::None
            }
            EditCommand::ReplaceInDocument {
                query,
                replacement,
                options,
                target_node_id,
            } => CommandResult::ReplacedCount(replace_in_document(
                &mut working,
                &query,
                &replacement,
                options,
                target_node_id.as_deref(),
            )),
        };

        validate_invariants(&working).map_err(OpsError::InvariantViolation)?;

        let previous = std::mem::replace(&mut self.current, working);
        self.undo_stack.push_back(previous);
        if self.undo_stack.len() > self.max_history {
            self.undo_stack.pop_front();
        }
        self.redo_stack.clear();

        Ok(result)
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo_stack.pop_back() else {
            return false;
        };
        let current = std::mem::replace(&mut self.current, previous);
        self.redo_stack.push(current);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.current, next);
        self.undo_stack.push_back(current);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }
}
