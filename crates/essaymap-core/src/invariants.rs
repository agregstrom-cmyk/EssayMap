//! Structural invariant validation enforcing PRD §7.4 Invariants 1–12.

use std::collections::{HashMap, HashSet};

use thiserror::Error;

use crate::model::{Edge, MapDocument};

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

/// Validates all 12 structural invariants defined in PRD §7.4.
pub fn validate_invariants(doc: &MapDocument) -> Result<(), Vec<InvariantViolation>> {
    let mut violations = Vec::new();

    // Invariant 1: Unique node IDs and edge IDs.
    let mut node_ids: HashSet<&str> = HashSet::with_capacity(doc.nodes.len());
    for node in &doc.nodes {
        if !node_ids.insert(node.id.as_str()) {
            violations.push(InvariantViolation::DuplicateNodeId(node.id.clone()));
        }
    }

    let mut edge_ids: HashSet<&str> = HashSet::with_capacity(doc.edges.len());
    let mut incoming_child_count: HashMap<&str, usize> = HashMap::new();
    let mut children_by_parent: HashMap<&str, Vec<(&str, u32)>> = HashMap::new();

    for edge in &doc.edges {
        let (edge_id, source, target, child_order) = match edge {
            Edge::Child {
                id,
                source,
                target,
                order,
            } => (id.as_str(), source.as_str(), target.as_str(), Some(*order)),
            Edge::CrossLink {
                id, source, target, ..
            } => (id.as_str(), source.as_str(), target.as_str(), None),
        };

        if !edge_ids.insert(edge_id) {
            violations.push(InvariantViolation::DuplicateEdgeId(edge_id.to_string()));
        }

        // Invariant 2: Every edge endpoint shall reference an existing node.
        if !node_ids.contains(source) {
            violations.push(InvariantViolation::MissingEdgeEndpoint {
                edge_id: edge_id.to_string(),
                node_id: source.to_string(),
            });
        }
        if !node_ids.contains(target) {
            violations.push(InvariantViolation::MissingEdgeEndpoint {
                edge_id: edge_id.to_string(),
                node_id: target.to_string(),
            });
        }

        // Invariant 11: Only child edges participate in hierarchy and sibling order.
        if let Some(order) = child_order {
            *incoming_child_count.entry(target).or_insert(0) += 1;
            children_by_parent
                .entry(source)
                .or_default()
                .push((target, order));
        }
    }

    // Invariant 3: Exactly one valid primary root with no incoming child edge.
    if !node_ids.contains(doc.root_node_id.as_str()) {
        violations.push(InvariantViolation::MissingPrimaryRoot(
            doc.root_node_id.clone(),
        ));
    } else if incoming_child_count
        .get(doc.root_node_id.as_str())
        .copied()
        .unwrap_or(0)
        > 0
    {
        violations.push(InvariantViolation::PrimaryRootHasParent(
            doc.root_node_id.clone(),
        ));
    }

    // Invariant 5: Detached roots must exist, be unique, not be primary root, and have no parent.
    let mut detached_set: HashSet<&str> = HashSet::with_capacity(doc.detached_root_ids.len());
    for det_id in &doc.detached_root_ids {
        let det = det_id.as_str();
        if det == doc.root_node_id.as_str() || !node_ids.contains(det) || !detached_set.insert(det)
        {
            violations.push(InvariantViolation::InvalidDetachedRoot(det_id.clone()));
            continue;
        }
        if incoming_child_count.get(det).copied().unwrap_or(0) > 0 {
            violations.push(InvariantViolation::DetachedRootHasParent(det_id.clone()));
        }
    }

    // Invariants 4 & 6: No node shall have more than one hierarchical parent.
    for (&target_id, &count) in &incoming_child_count {
        if count > 1 {
            violations.push(InvariantViolation::MultipleParents {
                node_id: target_id.to_string(),
                parent_count: count,
            });
        }
    }

    // Invariant 7: Child edges shall not contain cycles (3-colour DFS across all nodes).
    let mut colour: HashMap<&str, u8> = HashMap::with_capacity(doc.nodes.len());
    fn dfs_cycle<'a>(
        node_id: &'a str,
        children_by_parent: &HashMap<&'a str, Vec<(&'a str, u32)>>,
        colour: &mut HashMap<&'a str, u8>,
        violations: &mut Vec<InvariantViolation>,
    ) {
        colour.insert(node_id, 1);
        if let Some(children) = children_by_parent.get(node_id) {
            for &(child_id, _) in children {
                match colour.get(child_id).copied().unwrap_or(0) {
                    1 => {
                        violations
                            .push(InvariantViolation::ChildCycleDetected(child_id.to_string()));
                    }
                    0 => dfs_cycle(child_id, children_by_parent, colour, violations),
                    _ => {}
                }
            }
        }
        colour.insert(node_id, 2);
    }

    for node in &doc.nodes {
        if colour.get(node.id.as_str()).copied().unwrap_or(0) == 0 {
            dfs_cycle(
                node.id.as_str(),
                &children_by_parent,
                &mut colour,
                &mut violations,
            );
        }
    }

    // Invariants 8 & 9: Every node must be reachable from primary root or a detached root.
    let mut reachable: HashSet<&str> = HashSet::with_capacity(doc.nodes.len());
    let mut stack: Vec<&str> = Vec::new();
    if node_ids.contains(doc.root_node_id.as_str()) {
        stack.push(doc.root_node_id.as_str());
    }
    for &det in &detached_set {
        stack.push(det);
    }

    while let Some(curr) = stack.pop() {
        if !reachable.insert(curr) {
            continue;
        }
        if let Some(children) = children_by_parent.get(curr) {
            for &(child_id, _) in children {
                if node_ids.contains(child_id) && !reachable.contains(child_id) {
                    stack.push(child_id);
                }
            }
        }
    }

    for node in &doc.nodes {
        if !reachable.contains(node.id.as_str()) {
            violations.push(InvariantViolation::UnreachableNode(node.id.clone()));
        }
    }

    // Invariant 10: Sibling order shall be explicit, contiguous 0..n-1, and deterministic.
    for (&parent_id, children) in &children_by_parent {
        let mut found: Vec<u32> = children.iter().map(|(_, order)| *order).collect();
        found.sort_unstable();
        let expected: Vec<u32> = (0..found.len() as u32).collect();
        if found != expected {
            violations.push(InvariantViolation::InvalidSiblingOrder {
                parent_id: parent_id.to_string(),
                expected,
                found,
            });
        }
    }

    if violations.is_empty() {
        Ok(())
    } else {
        Err(violations)
    }
}
