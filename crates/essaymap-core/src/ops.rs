//! Minimal vertical-slice tree operations and deterministic outline projection (M1 TDD stub).

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::MapDocument;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum OpsError {
    #[error("node not found: {0}")]
    NodeNotFound(String),
    #[error("cannot add a sibling to the primary root node")]
    CannotAddSiblingToRoot,
    #[error("parent not found for node: {0}")]
    ParentNotFound(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutlineItem {
    pub node_id: String,
    pub text: String,
    pub level: usize,
    pub sibling_position: usize,
    pub sibling_count: usize,
    pub is_detached: bool,
}

impl MapDocument {
    pub fn new_essay(_title: impl Into<String>) -> Self {
        todo!("M1 TDD: implement MapDocument::new_essay after Red-phase verification")
    }
}

pub fn add_child(
    _doc: &mut MapDocument,
    _parent_id: &str,
    _text: impl Into<String>,
) -> Result<String, OpsError> {
    todo!("M1 TDD: implement add_child after Red-phase verification")
}

pub fn add_sibling(
    _doc: &mut MapDocument,
    _target_id: &str,
    _text: impl Into<String>,
) -> Result<String, OpsError> {
    todo!("M1 TDD: implement add_sibling after Red-phase verification")
}

pub fn edit_node_text(
    _doc: &mut MapDocument,
    _node_id: &str,
    _new_text: impl Into<String>,
) -> Result<(), OpsError> {
    todo!("M1 TDD: implement edit_node_text after Red-phase verification")
}

pub fn project_outline(_doc: &MapDocument) -> Vec<OutlineItem> {
    todo!("M1 TDD: implement project_outline after Red-phase verification")
}
