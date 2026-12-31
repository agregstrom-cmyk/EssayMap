//! Minimal vertical-slice tree operations and deterministic outline projection.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Map;
use thiserror::Error;
use uuid::Uuid;

use crate::invariants::InvariantViolation;
use crate::model::{Edge, LayoutMode, MapDocument, Node};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum OpsError {
    #[error("node not found: {0}")]
    NodeNotFound(String),
    #[error("edge not found: {0}")]
    EdgeNotFound(String),
    #[error("cannot add a sibling to the primary root node")]
    CannotAddSiblingToRoot,
    #[error("cannot add a parent above the primary root node")]
    CannotAddParentToPrimaryRoot,
    #[error("cannot delete the primary root node")]
    CannotDeletePrimaryRoot,
    #[error("cannot disconnect the primary root node")]
    CannotDisconnectPrimaryRoot,
    #[error("cannot move the primary root node")]
    CannotMovePrimaryRoot,
    #[error("cannot promote node: {0}")]
    CannotPromote(String),
    #[error("cannot demote first sibling: {0}")]
    CannotDemoteFirstSibling(String),
    #[error("parent not found for node: {0}")]
    ParentNotFound(String),
    #[error("operation would create a cycle between '{source}' and '{target}'")]
    CyclePrevented { source: String, target: String },
    #[error("cross-link cannot connect node '{0}' to itself")]
    SelfCrossLink(String),
    #[error("node '{0}' is not a detached root")]
    NodeNotDetached(String),
    #[error("selection cannot be empty")]
    EmptySelection,
    #[error("structural invariant violation: {0:?}")]
    InvariantViolation(Vec<InvariantViolation>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardBranch {
    pub root_id: String,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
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

fn new_node(id: String, text: String) -> Node {
    Node {
        id,
        text,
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

impl MapDocument {
    pub fn new_essay(title: impl Into<String>) -> Self {
        let root_id = "n_root".to_string();
        Self {
            format: "essaymap".to_string(),
            version: 1,
            root_node_id: root_id.clone(),
            detached_root_ids: Vec::new(),
            nodes: vec![new_node(root_id, title.into())],
            edges: Vec::new(),
            view: None,
            extra: Map::new(),
        }
    }
}

pub fn add_child(
    doc: &mut MapDocument,
    parent_id: &str,
    text: impl Into<String>,
) -> Result<String, OpsError> {
    if !doc.nodes.iter().any(|n| n.id == parent_id) {
        return Err(OpsError::NodeNotFound(parent_id.to_string()));
    }

    let next_order = doc
        .edges
        .iter()
        .filter(|e| matches!(e, Edge::Child { source, .. } if source == parent_id))
        .count() as u32;

    let new_id = format!("n_{}", Uuid::new_v4().simple());
    let edge_id = format!("e_{}", Uuid::new_v4().simple());

    doc.nodes.push(new_node(new_id.clone(), text.into()));
    doc.edges.push(Edge::Child {
        id: edge_id,
        source: parent_id.to_string(),
        target: new_id.clone(),
        order: next_order,
    });

    Ok(new_id)
}

pub fn add_sibling(
    doc: &mut MapDocument,
    target_id: &str,
    text: impl Into<String>,
) -> Result<String, OpsError> {
    if target_id == doc.root_node_id {
        return Err(OpsError::CannotAddSiblingToRoot);
    }

    if !doc.nodes.iter().any(|n| n.id == target_id) {
        return Err(OpsError::NodeNotFound(target_id.to_string()));
    }

    let (parent_id, target_order) = doc
        .edges
        .iter()
        .find_map(|e| match e {
            Edge::Child {
                source,
                target,
                order,
                ..
            } if target == target_id => Some((source.clone(), *order)),
            _ => None,
        })
        .ok_or_else(|| OpsError::ParentNotFound(target_id.to_string()))?;

    let insert_order = target_order + 1;
    for edge in &mut doc.edges {
        if let Edge::Child { source, order, .. } = edge
            && *source == parent_id
            && *order >= insert_order
        {
            *order += 1;
        }
    }

    let new_id = format!("n_{}", Uuid::new_v4().simple());
    let edge_id = format!("e_{}", Uuid::new_v4().simple());

    doc.nodes.push(new_node(new_id.clone(), text.into()));
    doc.edges.push(Edge::Child {
        id: edge_id,
        source: parent_id,
        target: new_id.clone(),
        order: insert_order,
    });

    Ok(new_id)
}

pub fn edit_node_text(
    doc: &mut MapDocument,
    node_id: &str,
    new_text: impl Into<String>,
) -> Result<(), OpsError> {
    let node = doc
        .nodes
        .iter_mut()
        .find(|n| n.id == node_id)
        .ok_or_else(|| OpsError::NodeNotFound(node_id.to_string()))?;
    node.text = new_text.into();
    Ok(())
}

pub fn project_outline(doc: &MapDocument) -> Vec<OutlineItem> {
    let nodes_by_id: HashMap<&str, &Node> = doc.nodes.iter().map(|n| (n.id.as_str(), n)).collect();

    let mut children_by_parent: HashMap<&str, Vec<(&str, u32)>> = HashMap::new();
    for edge in &doc.edges {
        if let Edge::Child {
            source,
            target,
            order,
            ..
        } = edge
        {
            children_by_parent
                .entry(source.as_str())
                .or_default()
                .push((target.as_str(), *order));
        }
    }

    for children in children_by_parent.values_mut() {
        children.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(b.0)));
    }

    struct OutlineWalker<'a> {
        nodes_by_id: HashMap<&'a str, &'a Node>,
        children_by_parent: HashMap<&'a str, Vec<(&'a str, u32)>>,
        visited: HashSet<&'a str>,
        out: Vec<OutlineItem>,
    }

    impl<'a> OutlineWalker<'a> {
        fn walk(
            &mut self,
            node_id: &'a str,
            level: usize,
            sibling_position: usize,
            sibling_count: usize,
            is_detached: bool,
        ) {
            if !self.visited.insert(node_id) {
                return;
            }
            let Some(node) = self.nodes_by_id.get(node_id) else {
                return;
            };

            self.out.push(OutlineItem {
                node_id: node.id.clone(),
                text: node.text.clone(),
                level,
                sibling_position,
                sibling_count,
                is_detached,
            });

            if let Some(children) = self.children_by_parent.get(node_id).cloned() {
                let total = children.len();
                for (idx, (child_id, _order)) in children.into_iter().enumerate() {
                    self.walk(child_id, level + 1, idx + 1, total, is_detached);
                }
            }
        }
    }

    let mut walker = OutlineWalker {
        nodes_by_id,
        children_by_parent,
        visited: HashSet::new(),
        out: Vec::with_capacity(doc.nodes.len()),
    };

    walker.walk(doc.root_node_id.as_str(), 0, 1, 1, false);
    walker.out
}

pub fn descendant_count(_doc: &MapDocument, _node_id: &str) -> Result<usize, OpsError> {
    todo!("M2 TDD: implement descendant_count after Red-phase verification")
}

pub fn add_parent(
    _doc: &mut MapDocument,
    _target_id: &str,
    _text: impl Into<String>,
) -> Result<String, OpsError> {
    todo!("M2 TDD: implement add_parent after Red-phase verification")
}

pub fn reorder_sibling(
    _doc: &mut MapDocument,
    _node_id: &str,
    _new_index: usize,
) -> Result<(), OpsError> {
    todo!("M2 TDD: implement reorder_sibling after Red-phase verification")
}

pub fn move_sibling_up(_doc: &mut MapDocument, _node_id: &str) -> Result<(), OpsError> {
    todo!("M2 TDD: implement move_sibling_up after Red-phase verification")
}

pub fn move_sibling_down(_doc: &mut MapDocument, _node_id: &str) -> Result<(), OpsError> {
    todo!("M2 TDD: implement move_sibling_down after Red-phase verification")
}

pub fn promote_node(_doc: &mut MapDocument, _node_id: &str) -> Result<(), OpsError> {
    todo!("M2 TDD: implement promote_node after Red-phase verification")
}

pub fn demote_node(_doc: &mut MapDocument, _node_id: &str) -> Result<(), OpsError> {
    todo!("M2 TDD: implement demote_node after Red-phase verification")
}

pub fn move_branch(
    _doc: &mut MapDocument,
    _node_id: &str,
    _new_parent_id: &str,
    _new_order: usize,
) -> Result<(), OpsError> {
    todo!("M2 TDD: implement move_branch after Red-phase verification")
}

pub fn delete_subtree(_doc: &mut MapDocument, _node_id: &str) -> Result<usize, OpsError> {
    todo!("M2 TDD: implement delete_subtree after Red-phase verification")
}

pub fn delete_node_only(_doc: &mut MapDocument, _node_id: &str) -> Result<(), OpsError> {
    todo!("M2 TDD: implement delete_node_only after Red-phase verification")
}

pub fn disconnect_branch(_doc: &mut MapDocument, _node_id: &str) -> Result<(), OpsError> {
    todo!("M2 TDD: implement disconnect_branch after Red-phase verification")
}

pub fn reconnect_branch(
    _doc: &mut MapDocument,
    _detached_root_id: &str,
    _target_parent_id: &str,
    _order: usize,
) -> Result<(), OpsError> {
    todo!("M2 TDD: implement reconnect_branch after Red-phase verification")
}

pub fn add_cross_link(
    _doc: &mut MapDocument,
    _source_id: &str,
    _target_id: &str,
    _label: Option<String>,
) -> Result<String, OpsError> {
    todo!("M2 TDD: implement add_cross_link after Red-phase verification")
}

pub fn edit_cross_link_label(
    _doc: &mut MapDocument,
    _edge_id: &str,
    _label: Option<String>,
) -> Result<(), OpsError> {
    todo!("M2 TDD: implement edit_cross_link_label after Red-phase verification")
}

pub fn delete_cross_link(_doc: &mut MapDocument, _edge_id: &str) -> Result<(), OpsError> {
    todo!("M2 TDD: implement delete_cross_link after Red-phase verification")
}

pub fn copy_branch(_doc: &MapDocument, _node_id: &str) -> Result<ClipboardBranch, OpsError> {
    todo!("M2 TDD: implement copy_branch after Red-phase verification")
}

pub fn cut_branch(_doc: &mut MapDocument, _node_id: &str) -> Result<ClipboardBranch, OpsError> {
    todo!("M2 TDD: implement cut_branch after Red-phase verification")
}

pub fn paste_branch(
    _doc: &mut MapDocument,
    _clipboard: &ClipboardBranch,
    _target_parent_id: &str,
    _order: Option<usize>,
) -> Result<String, OpsError> {
    todo!("M2 TDD: implement paste_branch after Red-phase verification")
}

pub fn duplicate_branch(_doc: &mut MapDocument, _node_id: &str) -> Result<String, OpsError> {
    todo!("M2 TDD: implement duplicate_branch after Red-phase verification")
}

pub fn delete_selected_subtrees(
    _doc: &mut MapDocument,
    _node_ids: &[&str],
) -> Result<usize, OpsError> {
    todo!("M2 TDD: implement delete_selected_subtrees after Red-phase verification")
}

pub fn disconnect_selected_branches(
    _doc: &mut MapDocument,
    _node_ids: &[&str],
) -> Result<(), OpsError> {
    todo!("M2 TDD: implement disconnect_selected_branches after Red-phase verification")
}

pub fn move_selected_branches(
    _doc: &mut MapDocument,
    _node_ids: &[&str],
    _target_parent_id: &str,
) -> Result<(), OpsError> {
    todo!("M2 TDD: implement move_selected_branches after Red-phase verification")
}
