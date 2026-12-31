//! Structural invariant validation enforcing PRD §7.4 Invariants 1–12 (M2 TDD stub).

use thiserror::Error;

use crate::model::MapDocument;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum InvariantViolation {
    #[error("duplicate node ID: {0}")]
    DuplicateNodeId(String),
    #[error("duplicate edge ID: {0}")]
    DuplicateEdgeId(String),
    #[error("edge '{edge_id}' references missing node '{node_id}'")]
    MissingEdgeEndpoint { edge_id: String, node_id: String },
    #[error("primary root node '{0}' is missing from nodes collection")]
    MissingPrimaryRoot(String),
    #[error("primary root node '{0}' must not have an incoming child edge")]
    PrimaryRootHasParent(String),
    #[error("node '{node_id}' has {parent_count} hierarchical parents (must be at most 1)")]
    MultipleParents {
        node_id: String,
        parent_count: usize,
    },
    #[error("detached root '{0}' is invalid (missing, duplicate, or primary root)")]
    InvalidDetachedRoot(String),
    #[error("detached root '{0}' must not have an incoming child edge")]
    DetachedRootHasParent(String),
    #[error("child edges contain a cycle involving node '{0}'")]
    ChildCycleDetected(String),
    #[error("node '{0}' is unreachable from primary root or any detached root")]
    UnreachableNode(String),
    #[error(
        "siblings of parent '{parent_id}' have non-contiguous order: expected {expected:?}, found {found:?}"
    )]
    InvalidSiblingOrder {
        parent_id: String,
        expected: Vec<u32>,
        found: Vec<u32>,
    },
}

pub fn validate_invariants(_doc: &MapDocument) -> Result<(), Vec<InvariantViolation>> {
    todo!("M2 TDD: implement validate_invariants after Red-phase verification")
}
