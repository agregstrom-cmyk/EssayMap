//! Tree editing operations, detached branches, cross-links, clipboard, and deterministic outline projection.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Map;
use thiserror::Error;
use uuid::Uuid;

use crate::invariants::InvariantViolation;
use crate::model::{Edge, LayoutMode, MapDocument, Node};
use crate::rich_content::RichContentError;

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
    #[error("operation would create a cycle between '{node_id}' and '{target}'")]
    CyclePrevented { node_id: String, target: String },
    #[error("cross-link cannot connect node '{0}' to itself")]
    SelfCrossLink(String),
    #[error("node '{0}' is not a detached root")]
    NodeNotDetached(String),
    #[error("selection cannot be empty")]
    EmptySelection,
    #[error("rich content error: {0}")]
    RichContent(#[from] RichContentError),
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

fn ensure_node_exists(doc: &MapDocument, node_id: &str) -> Result<(), OpsError> {
    if doc.nodes.iter().any(|n| n.id == node_id) {
        Ok(())
    } else {
        Err(OpsError::NodeNotFound(node_id.to_string()))
    }
}

fn find_parent_and_order(doc: &MapDocument, node_id: &str) -> Option<(String, u32)> {
    doc.edges.iter().find_map(|e| match e {
        Edge::Child {
            source,
            target,
            order,
            ..
        } if target == node_id => Some((source.clone(), *order)),
        _ => None,
    })
}

fn reindex_children(edges: &mut [Edge], parent_id: &str) {
    let mut indices: Vec<(usize, u32, String)> = edges
        .iter()
        .enumerate()
        .filter_map(|(idx, e)| match e {
            Edge::Child {
                id, source, order, ..
            } if source == parent_id => Some((idx, *order, id.clone())),
            _ => None,
        })
        .collect();

    indices.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.2.cmp(&b.2)));

    for (new_order, (edge_idx, _, _)) in indices.into_iter().enumerate() {
        if let Edge::Child { order, .. } = &mut edges[edge_idx] {
            *order = new_order as u32;
        }
    }
}

fn collect_subtree_ids(doc: &MapDocument, root_id: &str) -> HashSet<String> {
    let mut children_by_parent: HashMap<&str, Vec<&str>> = HashMap::new();
    for edge in &doc.edges {
        if let Edge::Child { source, target, .. } = edge {
            children_by_parent
                .entry(source.as_str())
                .or_default()
                .push(target.as_str());
        }
    }

    let mut visited = HashSet::new();
    let mut stack = vec![root_id];
    while let Some(curr) = stack.pop() {
        if !visited.insert(curr.to_string()) {
            continue;
        }
        if let Some(children) = children_by_parent.get(curr) {
            for &child in children {
                stack.push(child);
            }
        }
    }
    visited
}

fn maximal_selected_roots(doc: &MapDocument, node_ids: &[&str]) -> Result<Vec<String>, OpsError> {
    if node_ids.is_empty() {
        return Err(OpsError::EmptySelection);
    }

    let mut unique_ids = Vec::new();
    let mut seen = HashSet::new();
    for &id in node_ids {
        ensure_node_exists(doc, id)?;
        if seen.insert(id) {
            unique_ids.push(id);
        }
    }

    let mut parent_map: HashMap<&str, &str> = HashMap::new();
    for edge in &doc.edges {
        if let Edge::Child { source, target, .. } = edge {
            parent_map.insert(target.as_str(), source.as_str());
        }
    }

    let selected_set: HashSet<&str> = unique_ids.iter().copied().collect();
    let mut roots = Vec::new();
    for id in unique_ids {
        let mut cursor = parent_map.get(id).copied();
        let mut has_selected_ancestor = false;
        let mut guard = HashSet::new();
        while let Some(p) = cursor {
            if !guard.insert(p) {
                break;
            }
            if selected_set.contains(p) {
                has_selected_ancestor = true;
                break;
            }
            cursor = parent_map.get(p).copied();
        }
        if !has_selected_ancestor {
            roots.push(id.to_string());
        }
    }

    Ok(roots)
}

fn instantiate_clipboard_subgraph(
    doc: &mut MapDocument,
    clipboard: &ClipboardBranch,
) -> Result<String, OpsError> {
    let mut id_map: HashMap<String, String> = HashMap::with_capacity(clipboard.nodes.len());
    for node in &clipboard.nodes {
        id_map.insert(node.id.clone(), format!("n_{}", Uuid::new_v4().simple()));
    }

    let new_root_id = id_map
        .get(&clipboard.root_id)
        .cloned()
        .ok_or_else(|| OpsError::NodeNotFound(clipboard.root_id.clone()))?;

    for node in &clipboard.nodes {
        let mut cloned = node.clone();
        cloned.id = id_map[&node.id].clone();
        doc.nodes.push(cloned);
    }

    for edge in &clipboard.edges {
        match edge {
            Edge::Child {
                source,
                target,
                order,
                ..
            } => {
                if let (Some(new_src), Some(new_tgt)) = (id_map.get(source), id_map.get(target)) {
                    doc.edges.push(Edge::Child {
                        id: format!("e_{}", Uuid::new_v4().simple()),
                        source: new_src.clone(),
                        target: new_tgt.clone(),
                        order: *order,
                    });
                }
            }
            Edge::CrossLink {
                source,
                target,
                label,
                ..
            } => {
                if let (Some(new_src), Some(new_tgt)) = (id_map.get(source), id_map.get(target)) {
                    doc.edges.push(Edge::CrossLink {
                        id: format!("e_{}", Uuid::new_v4().simple()),
                        source: new_src.clone(),
                        target: new_tgt.clone(),
                        label: label.clone(),
                    });
                }
            }
        }
    }

    Ok(new_root_id)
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
    ensure_node_exists(doc, parent_id)?;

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

    ensure_node_exists(doc, target_id)?;

    let (parent_id, target_order) = find_parent_and_order(doc, target_id)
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

    let detached_total = doc.detached_root_ids.len();
    for (idx, det_id) in doc.detached_root_ids.iter().enumerate() {
        walker.walk(det_id.as_str(), 0, idx + 1, detached_total, true);
    }

    walker.out
}

pub fn descendant_count(doc: &MapDocument, node_id: &str) -> Result<usize, OpsError> {
    ensure_node_exists(doc, node_id)?;
    Ok(collect_subtree_ids(doc, node_id).len().saturating_sub(1))
}

pub fn add_parent(
    doc: &mut MapDocument,
    target_id: &str,
    text: impl Into<String>,
) -> Result<String, OpsError> {
    if target_id == doc.root_node_id {
        return Err(OpsError::CannotAddParentToPrimaryRoot);
    }
    ensure_node_exists(doc, target_id)?;

    let new_parent_id = format!("n_{}", Uuid::new_v4().simple());
    doc.nodes.push(new_node(new_parent_id.clone(), text.into()));

    if let Some(pos) = doc.detached_root_ids.iter().position(|id| id == target_id) {
        doc.detached_root_ids[pos] = new_parent_id.clone();
    } else if let Some(edge) = doc
        .edges
        .iter_mut()
        .find(|e| matches!(e, Edge::Child { target, .. } if target == target_id))
    {
        if let Edge::Child { target, .. } = edge {
            *target = new_parent_id.clone();
        }
    } else {
        return Err(OpsError::ParentNotFound(target_id.to_string()));
    }

    doc.edges.push(Edge::Child {
        id: format!("e_{}", Uuid::new_v4().simple()),
        source: new_parent_id.clone(),
        target: target_id.to_string(),
        order: 0,
    });

    Ok(new_parent_id)
}

pub fn reorder_sibling(
    doc: &mut MapDocument,
    node_id: &str,
    new_index: usize,
) -> Result<(), OpsError> {
    ensure_node_exists(doc, node_id)?;
    let (parent_id, _) = find_parent_and_order(doc, node_id)
        .ok_or_else(|| OpsError::ParentNotFound(node_id.to_string()))?;

    let mut sibling_edge_indices: Vec<(usize, u32, String)> = doc
        .edges
        .iter()
        .enumerate()
        .filter_map(|(idx, e)| match e {
            Edge::Child {
                source,
                target,
                order,
                ..
            } if *source == parent_id => Some((idx, *order, target.clone())),
            _ => None,
        })
        .collect();

    sibling_edge_indices.sort_by_key(|(_, order, _)| *order);

    let Some(curr_pos) = sibling_edge_indices
        .iter()
        .position(|(_, _, target)| target == node_id)
    else {
        return Err(OpsError::ParentNotFound(node_id.to_string()));
    };

    let moving = sibling_edge_indices.remove(curr_pos);
    let clamped = new_index.min(sibling_edge_indices.len());
    sibling_edge_indices.insert(clamped, moving);

    for (ord, (edge_idx, _, _)) in sibling_edge_indices.into_iter().enumerate() {
        if let Edge::Child { order, .. } = &mut doc.edges[edge_idx] {
            *order = ord as u32;
        }
    }

    Ok(())
}

pub fn move_sibling_up(doc: &mut MapDocument, node_id: &str) -> Result<(), OpsError> {
    ensure_node_exists(doc, node_id)?;
    let (_, current_order) = find_parent_and_order(doc, node_id)
        .ok_or_else(|| OpsError::ParentNotFound(node_id.to_string()))?;
    if current_order == 0 {
        return Ok(());
    }
    reorder_sibling(doc, node_id, (current_order - 1) as usize)
}

pub fn move_sibling_down(doc: &mut MapDocument, node_id: &str) -> Result<(), OpsError> {
    ensure_node_exists(doc, node_id)?;
    let (parent_id, current_order) = find_parent_and_order(doc, node_id)
        .ok_or_else(|| OpsError::ParentNotFound(node_id.to_string()))?;
    let sibling_count = doc
        .edges
        .iter()
        .filter(|e| matches!(e, Edge::Child { source, .. } if *source == parent_id))
        .count() as u32;
    if current_order + 1 >= sibling_count {
        return Ok(());
    }
    reorder_sibling(doc, node_id, (current_order + 1) as usize)
}

pub fn promote_node(doc: &mut MapDocument, node_id: &str) -> Result<(), OpsError> {
    ensure_node_exists(doc, node_id)?;
    if node_id == doc.root_node_id || doc.detached_root_ids.iter().any(|id| id == node_id) {
        return Err(OpsError::CannotPromote(node_id.to_string()));
    }

    let (parent_id, _) = find_parent_and_order(doc, node_id)
        .ok_or_else(|| OpsError::CannotPromote(node_id.to_string()))?;

    let Some((grandparent_id, parent_order)) = find_parent_and_order(doc, &parent_id) else {
        return Err(OpsError::CannotPromote(node_id.to_string()));
    };

    move_branch(doc, node_id, &grandparent_id, (parent_order + 1) as usize)
}

pub fn demote_node(doc: &mut MapDocument, node_id: &str) -> Result<(), OpsError> {
    ensure_node_exists(doc, node_id)?;
    let (parent_id, current_order) = find_parent_and_order(doc, node_id)
        .ok_or_else(|| OpsError::ParentNotFound(node_id.to_string()))?;

    if current_order == 0 {
        return Err(OpsError::CannotDemoteFirstSibling(node_id.to_string()));
    }

    let prev_sibling_id = doc
        .edges
        .iter()
        .find_map(|e| match e {
            Edge::Child {
                source,
                target,
                order,
                ..
            } if *source == parent_id && *order == current_order - 1 => Some(target.clone()),
            _ => None,
        })
        .ok_or_else(|| OpsError::CannotDemoteFirstSibling(node_id.to_string()))?;

    let prev_child_count = doc
        .edges
        .iter()
        .filter(|e| matches!(e, Edge::Child { source, .. } if *source == prev_sibling_id))
        .count();

    move_branch(doc, node_id, &prev_sibling_id, prev_child_count)
}

pub fn move_branch(
    doc: &mut MapDocument,
    node_id: &str,
    new_parent_id: &str,
    new_order: usize,
) -> Result<(), OpsError> {
    if node_id == doc.root_node_id {
        return Err(OpsError::CannotMovePrimaryRoot);
    }
    ensure_node_exists(doc, node_id)?;
    ensure_node_exists(doc, new_parent_id)?;

    let subtree = collect_subtree_ids(doc, node_id);
    if subtree.contains(new_parent_id) {
        return Err(OpsError::CyclePrevented {
            node_id: node_id.to_string(),
            target: new_parent_id.to_string(),
        });
    }

    let old_parent = find_parent_and_order(doc, node_id).map(|(p, _)| p);
    doc.detached_root_ids.retain(|id| id != node_id);
    doc.edges
        .retain(|e| !matches!(e, Edge::Child { target, .. } if target == node_id));

    if let Some(ref old_p) = old_parent {
        reindex_children(&mut doc.edges, old_p);
    }

    let existing_count = doc
        .edges
        .iter()
        .filter(|e| matches!(e, Edge::Child { source, .. } if source == new_parent_id))
        .count();
    let insert_at = new_order.min(existing_count) as u32;

    for edge in &mut doc.edges {
        if let Edge::Child { source, order, .. } = edge
            && source == new_parent_id
            && *order >= insert_at
        {
            *order += 1;
        }
    }

    doc.edges.push(Edge::Child {
        id: format!("e_{}", Uuid::new_v4().simple()),
        source: new_parent_id.to_string(),
        target: node_id.to_string(),
        order: insert_at,
    });

    Ok(())
}

pub fn delete_subtree(doc: &mut MapDocument, node_id: &str) -> Result<usize, OpsError> {
    if node_id == doc.root_node_id {
        return Err(OpsError::CannotDeletePrimaryRoot);
    }
    ensure_node_exists(doc, node_id)?;

    let old_parent = find_parent_and_order(doc, node_id).map(|(p, _)| p);
    let to_remove = collect_subtree_ids(doc, node_id);
    let removed_count = to_remove.len();

    doc.nodes.retain(|n| !to_remove.contains(&n.id));
    doc.detached_root_ids.retain(|id| !to_remove.contains(id));
    doc.edges.retain(|e| match e {
        Edge::Child { source, target, .. } | Edge::CrossLink { source, target, .. } => {
            !to_remove.contains(source) && !to_remove.contains(target)
        }
    });

    if let Some(view) = &mut doc.view
        && let Some(collapsed) = &mut view.collapsed_node_ids
    {
        collapsed.retain(|id| !to_remove.contains(id));
    }

    if let Some(parent_id) = old_parent {
        reindex_children(&mut doc.edges, &parent_id);
    }

    Ok(removed_count)
}

pub fn delete_node_only(doc: &mut MapDocument, node_id: &str) -> Result<(), OpsError> {
    if node_id == doc.root_node_id {
        return Err(OpsError::CannotDeletePrimaryRoot);
    }
    ensure_node_exists(doc, node_id)?;

    let mut direct_children: Vec<(String, u32)> = doc
        .edges
        .iter()
        .filter_map(|e| match e {
            Edge::Child {
                source,
                target,
                order,
                ..
            } if source == node_id => Some((target.clone(), *order)),
            _ => None,
        })
        .collect();
    direct_children.sort_by_key(|(_, ord)| *ord);
    let child_ids: Vec<String> = direct_children.into_iter().map(|(id, _)| id).collect();

    if let Some(det_pos) = doc.detached_root_ids.iter().position(|id| id == node_id) {
        doc.detached_root_ids.remove(det_pos);
        for (offset, child_id) in child_ids.into_iter().enumerate() {
            doc.detached_root_ids.insert(det_pos + offset, child_id);
        }
        doc.edges.retain(|e| match e {
            Edge::Child { source, target, .. } | Edge::CrossLink { source, target, .. } => {
                source != node_id && target != node_id
            }
        });
    } else if let Some((parent_id, node_order)) = find_parent_and_order(doc, node_id) {
        doc.edges.retain(|e| match e {
            Edge::Child { source, target, .. } | Edge::CrossLink { source, target, .. } => {
                source != node_id && target != node_id
            }
        });

        // Collect remaining siblings of parent in order, splice children at `node_order`.
        let mut sibling_edges: Vec<(usize, u32)> = doc
            .edges
            .iter()
            .enumerate()
            .filter_map(|(idx, e)| match e {
                Edge::Child { source, order, .. } if *source == parent_id => Some((idx, *order)),
                _ => None,
            })
            .collect();
        sibling_edges.sort_by_key(|(_, ord)| *ord);

        let shift = child_ids.len() as u32;
        for (edge_idx, old_ord) in sibling_edges {
            if let Edge::Child { order, .. } = &mut doc.edges[edge_idx]
                && old_ord > node_order
            {
                *order = old_ord - 1 + shift;
            }
        }

        for (offset, child_id) in child_ids.into_iter().enumerate() {
            doc.edges.push(Edge::Child {
                id: format!("e_{}", Uuid::new_v4().simple()),
                source: parent_id.clone(),
                target: child_id,
                order: node_order + offset as u32,
            });
        }
        reindex_children(&mut doc.edges, &parent_id);
    } else {
        return Err(OpsError::ParentNotFound(node_id.to_string()));
    }

    doc.nodes.retain(|n| n.id != node_id);
    if let Some(view) = &mut doc.view
        && let Some(collapsed) = &mut view.collapsed_node_ids
    {
        collapsed.retain(|id| id != node_id);
    }

    Ok(())
}

pub fn disconnect_branch(doc: &mut MapDocument, node_id: &str) -> Result<(), OpsError> {
    if node_id == doc.root_node_id {
        return Err(OpsError::CannotDisconnectPrimaryRoot);
    }
    ensure_node_exists(doc, node_id)?;

    if doc.detached_root_ids.iter().any(|id| id == node_id) {
        return Ok(());
    }

    let old_parent = find_parent_and_order(doc, node_id).map(|(p, _)| p);
    doc.edges
        .retain(|e| !matches!(e, Edge::Child { target, .. } if target == node_id));
    if let Some(parent_id) = old_parent {
        reindex_children(&mut doc.edges, &parent_id);
    }

    doc.detached_root_ids.push(node_id.to_string());
    Ok(())
}

pub fn reconnect_branch(
    doc: &mut MapDocument,
    detached_root_id: &str,
    target_parent_id: &str,
    order: usize,
) -> Result<(), OpsError> {
    if !doc
        .detached_root_ids
        .iter()
        .any(|id| id == detached_root_id)
    {
        return Err(OpsError::NodeNotDetached(detached_root_id.to_string()));
    }
    move_branch(doc, detached_root_id, target_parent_id, order)
}

pub fn add_cross_link(
    doc: &mut MapDocument,
    source_id: &str,
    target_id: &str,
    label: Option<String>,
) -> Result<String, OpsError> {
    ensure_node_exists(doc, source_id)?;
    ensure_node_exists(doc, target_id)?;
    if source_id == target_id {
        return Err(OpsError::SelfCrossLink(source_id.to_string()));
    }

    let edge_id = format!("e_{}", Uuid::new_v4().simple());
    doc.edges.push(Edge::CrossLink {
        id: edge_id.clone(),
        source: source_id.to_string(),
        target: target_id.to_string(),
        label,
    });
    Ok(edge_id)
}

pub fn edit_cross_link_label(
    doc: &mut MapDocument,
    edge_id: &str,
    label: Option<String>,
) -> Result<(), OpsError> {
    let edge = doc
        .edges
        .iter_mut()
        .find(|e| matches!(e, Edge::CrossLink { id, .. } if id == edge_id))
        .ok_or_else(|| OpsError::EdgeNotFound(edge_id.to_string()))?;

    if let Edge::CrossLink { label: slot, .. } = edge {
        *slot = label;
    }
    Ok(())
}

pub fn delete_cross_link(doc: &mut MapDocument, edge_id: &str) -> Result<(), OpsError> {
    let before = doc.edges.len();
    doc.edges
        .retain(|e| !matches!(e, Edge::CrossLink { id, .. } if id == edge_id));
    if doc.edges.len() == before {
        return Err(OpsError::EdgeNotFound(edge_id.to_string()));
    }
    Ok(())
}

pub fn copy_branch(doc: &MapDocument, node_id: &str) -> Result<ClipboardBranch, OpsError> {
    ensure_node_exists(doc, node_id)?;
    let subtree = collect_subtree_ids(doc, node_id);

    let nodes: Vec<Node> = doc
        .nodes
        .iter()
        .filter(|n| subtree.contains(&n.id))
        .cloned()
        .collect();

    // PRD §7.5: Preserve internal hierarchy & internal cross-links; omit external cross-links.
    let edges: Vec<Edge> = doc
        .edges
        .iter()
        .filter(|e| match e {
            Edge::Child { source, target, .. } | Edge::CrossLink { source, target, .. } => {
                subtree.contains(source) && subtree.contains(target)
            }
        })
        .cloned()
        .collect();

    Ok(ClipboardBranch {
        root_id: node_id.to_string(),
        nodes,
        edges,
    })
}

pub fn cut_branch(doc: &mut MapDocument, node_id: &str) -> Result<ClipboardBranch, OpsError> {
    let clip = copy_branch(doc, node_id)?;
    delete_subtree(doc, node_id)?;
    Ok(clip)
}

pub fn paste_branch(
    doc: &mut MapDocument,
    clipboard: &ClipboardBranch,
    target_parent_id: &str,
    order: Option<usize>,
) -> Result<String, OpsError> {
    ensure_node_exists(doc, target_parent_id)?;
    let new_root_id = instantiate_clipboard_subgraph(doc, clipboard)?;

    let existing_count = doc
        .edges
        .iter()
        .filter(|e| matches!(e, Edge::Child { source, .. } if source == target_parent_id))
        .count();
    let insert_at = order.unwrap_or(existing_count).min(existing_count) as u32;

    for edge in &mut doc.edges {
        if let Edge::Child { source, order, .. } = edge
            && source == target_parent_id
            && *order >= insert_at
        {
            *order += 1;
        }
    }

    doc.edges.push(Edge::Child {
        id: format!("e_{}", Uuid::new_v4().simple()),
        source: target_parent_id.to_string(),
        target: new_root_id.clone(),
        order: insert_at,
    });

    Ok(new_root_id)
}

pub fn duplicate_branch(doc: &mut MapDocument, node_id: &str) -> Result<String, OpsError> {
    if node_id == doc.root_node_id {
        return Err(OpsError::CannotAddSiblingToRoot);
    }
    let clip = copy_branch(doc, node_id)?;

    if doc.detached_root_ids.iter().any(|id| id == node_id) {
        let new_root_id = instantiate_clipboard_subgraph(doc, &clip)?;
        doc.detached_root_ids.push(new_root_id.clone());
        Ok(new_root_id)
    } else if let Some((parent_id, target_order)) = find_parent_and_order(doc, node_id) {
        paste_branch(doc, &clip, &parent_id, Some((target_order + 1) as usize))
    } else {
        Err(OpsError::ParentNotFound(node_id.to_string()))
    }
}

pub fn delete_selected_subtrees(
    doc: &mut MapDocument,
    node_ids: &[&str],
) -> Result<usize, OpsError> {
    let roots = maximal_selected_roots(doc, node_ids)?;
    if roots.iter().any(|id| id == &doc.root_node_id) {
        return Err(OpsError::CannotDeletePrimaryRoot);
    }
    let mut total = 0;
    for root in roots {
        total += delete_subtree(doc, &root)?;
    }
    Ok(total)
}

pub fn disconnect_selected_branches(
    doc: &mut MapDocument,
    node_ids: &[&str],
) -> Result<(), OpsError> {
    let roots = maximal_selected_roots(doc, node_ids)?;
    if roots.iter().any(|id| id == &doc.root_node_id) {
        return Err(OpsError::CannotDisconnectPrimaryRoot);
    }
    for root in roots {
        disconnect_branch(doc, &root)?;
    }
    Ok(())
}

pub fn move_selected_branches(
    doc: &mut MapDocument,
    node_ids: &[&str],
    target_parent_id: &str,
) -> Result<(), OpsError> {
    ensure_node_exists(doc, target_parent_id)?;
    let roots = maximal_selected_roots(doc, node_ids)?;
    for root in &roots {
        if root == &doc.root_node_id {
            return Err(OpsError::CannotMovePrimaryRoot);
        }
        if collect_subtree_ids(doc, root).contains(target_parent_id) {
            return Err(OpsError::CyclePrevented {
                node_id: root.clone(),
                target: target_parent_id.to_string(),
            });
        }
    }
    for root in roots {
        let next_order = doc
            .edges
            .iter()
            .filter(|e| matches!(e, Edge::Child { source, .. } if source == target_parent_id))
            .count();
        move_branch(doc, &root, target_parent_id, next_order)?;
    }
    Ok(())
}
