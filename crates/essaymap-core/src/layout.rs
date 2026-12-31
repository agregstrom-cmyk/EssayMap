//! Balanced radial auto-layout, rigid subtree drag, collision nudging, and viewport culling.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::model::{Edge, LayoutMode, MapDocument, Node, Position, ViewState};
use crate::ops::OpsError;

pub const MIN_ZOOM: f64 = 0.1;
pub const MAX_ZOOM: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn from_center(cx: f64, cy: f64, width: f64, height: f64) -> Self {
        Self {
            x: cx - width / 2.0,
            y: cy - height / 2.0,
            width,
            height,
        }
    }

    pub fn center_x(&self) -> f64 {
        self.x + self.width / 2.0
    }

    pub fn center_y(&self) -> f64 {
        self.y + self.height / 2.0
    }

    pub fn intersects(&self, other: &Rect, padding: f64) -> bool {
        self.x - padding < other.x + other.width
            && self.x + self.width + padding > other.x
            && self.y - padding < other.y + other.height
            && self.y + self.height + padding > other.y
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RadialSide {
    Root,
    Left,
    Right,
    Detached,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionedNode {
    pub node_id: String,
    pub position: Position,
    pub bounds: Rect,
    pub side: RadialSide,
    pub is_detached: bool,
    pub layout_mode: LayoutMode,
    pub hidden_descendant_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutConfig {
    pub horizontal_gap: f64,
    pub vertical_gap: f64,
    pub min_node_width: f64,
    pub max_node_width: f64,
    pub node_height: f64,
    pub char_width: f64,
    pub detached_gap: f64,
    pub collision_padding: f64,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            horizontal_gap: 64.0,
            vertical_gap: 24.0,
            min_node_width: 120.0,
            max_node_width: 300.0,
            node_height: 44.0,
            char_width: 8.0,
            detached_gap: 96.0,
            collision_padding: 8.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RadialLayout {
    pub nodes: Vec<PositionedNode>,
}

impl RadialLayout {
    pub fn node(&self, node_id: &str) -> Option<&PositionedNode> {
        self.nodes.iter().find(|n| n.node_id == node_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ViewportTransform {
    pub zoom: f64,
    pub viewport: Position,
}

#[derive(Debug, Clone)]
pub struct CulledView<'a> {
    pub nodes: Vec<&'a PositionedNode>,
    pub child_edges: Vec<(&'a str, &'a str)>,
}

fn measure_node(node: &Node, config: &LayoutConfig) -> (f64, f64) {
    let char_count = node.text.chars().count() as f64;
    let width =
        (char_count * config.char_width + 32.0).clamp(config.min_node_width, config.max_node_width);
    (width, config.node_height)
}

fn build_children_map(doc: &MapDocument) -> HashMap<&str, Vec<&str>> {
    let mut temp: HashMap<&str, Vec<(&str, u32)>> = HashMap::new();
    for edge in &doc.edges {
        if let Edge::Child {
            source,
            target,
            order,
            ..
        } = edge
        {
            temp.entry(source.as_str())
                .or_default()
                .push((target.as_str(), *order));
        }
    }

    let mut children_map: HashMap<&str, Vec<&str>> = HashMap::with_capacity(temp.len());
    for (parent, mut kids) in temp {
        kids.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(b.0)));
        children_map.insert(parent, kids.into_iter().map(|(id, _)| id).collect());
    }
    children_map
}

fn compute_total_descendants<'a>(
    node_id: &'a str,
    children_map: &HashMap<&'a str, Vec<&'a str>>,
    memo: &mut HashMap<&'a str, usize>,
    visiting: &mut HashSet<&'a str>,
) -> usize {
    if let Some(&cached) = memo.get(node_id) {
        return cached;
    }
    if !visiting.insert(node_id) {
        return 0;
    }
    let mut count = 0usize;
    if let Some(children) = children_map.get(node_id) {
        for &child in children {
            count += 1 + compute_total_descendants(child, children_map, memo, visiting);
        }
    }
    visiting.remove(node_id);
    memo.insert(node_id, count);
    count
}

fn compute_radial_layout_inner(
    doc: &MapDocument,
    config: &LayoutConfig,
    respect_collapsed: bool,
) -> RadialLayout {
    let nodes_by_id: HashMap<&str, &Node> = doc.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let children_map = build_children_map(doc);

    let collapsed_set: HashSet<&str> = if respect_collapsed {
        doc.view
            .as_ref()
            .and_then(|v| v.collapsed_node_ids.as_ref())
            .map(|ids| ids.iter().map(String::as_str).collect())
            .unwrap_or_default()
    } else {
        HashSet::new()
    };

    let mut desc_memo: HashMap<&str, usize> = HashMap::with_capacity(doc.nodes.len());
    let mut visiting = HashSet::new();
    let mut size_map: HashMap<&str, (f64, f64)> = HashMap::with_capacity(doc.nodes.len());
    for node in &doc.nodes {
        size_map.insert(node.id.as_str(), measure_node(node, config));
    }

    // Bottom-up visible subtree height calculation.
    let mut height_memo: HashMap<&str, f64> = HashMap::with_capacity(doc.nodes.len());
    fn subtree_height<'a>(
        node_id: &'a str,
        children_map: &HashMap<&'a str, Vec<&'a str>>,
        collapsed_set: &HashSet<&'a str>,
        size_map: &HashMap<&'a str, (f64, f64)>,
        height_memo: &mut HashMap<&'a str, f64>,
        visiting: &mut HashSet<&'a str>,
        config: &LayoutConfig,
    ) -> f64 {
        if let Some(&h) = height_memo.get(node_id) {
            return h;
        }
        let own_h = size_map
            .get(node_id)
            .map(|(_, h)| *h)
            .unwrap_or(config.node_height);
        if collapsed_set.contains(node_id) || !visiting.insert(node_id) {
            height_memo.insert(node_id, own_h);
            return own_h;
        }

        let total = if let Some(children) = children_map.get(node_id) {
            if children.is_empty() {
                own_h
            } else {
                let mut sum = 0.0;
                for &child in children {
                    sum += subtree_height(
                        child,
                        children_map,
                        collapsed_set,
                        size_map,
                        height_memo,
                        visiting,
                        config,
                    );
                }
                sum += config.vertical_gap * (children.len().saturating_sub(1) as f64);
                own_h.max(sum)
            }
        } else {
            own_h
        };

        visiting.remove(node_id);
        height_memo.insert(node_id, total);
        total
    }

    let mut positioned = Vec::with_capacity(doc.nodes.len());
    let mut placed_ids: HashSet<&str> = HashSet::with_capacity(doc.nodes.len());

    struct Placer<'doc, 'b> {
        nodes_by_id: &'b HashMap<&'doc str, &'doc Node>,
        children_map: &'b HashMap<&'doc str, Vec<&'doc str>>,
        collapsed_set: &'b HashSet<&'doc str>,
        size_map: &'b HashMap<&'doc str, (f64, f64)>,
        height_memo: &'b HashMap<&'doc str, f64>,
        desc_memo: &'b mut HashMap<&'doc str, usize>,
        placed_ids: &'b mut HashSet<&'doc str>,
        out: &'b mut Vec<PositionedNode>,
        config: &'b LayoutConfig,
    }

    impl<'doc> Placer<'doc, '_> {
        fn place_branch(
            &mut self,
            node_id: &'doc str,
            parent_outer_x: f64,
            band_top: f64,
            side: RadialSide,
            is_detached: bool,
        ) {
            if !self.placed_ids.insert(node_id) {
                return;
            }
            let Some(&node) = self.nodes_by_id.get(node_id) else {
                return;
            };
            let (w, h) = self
                .size_map
                .get(node_id)
                .copied()
                .unwrap_or((self.config.min_node_width, self.config.node_height));
            let band_h = self.height_memo.get(node_id).copied().unwrap_or(h);
            let dir = if side == RadialSide::Left { -1.0 } else { 1.0 };

            let auto_pos = if parent_outer_x.is_nan() {
                Position {
                    x: 0.0,
                    y: band_top + band_h / 2.0,
                }
            } else {
                Position {
                    x: parent_outer_x + dir * (self.config.horizontal_gap + w / 2.0),
                    y: band_top + band_h / 2.0,
                }
            };

            let (final_pos, mode) = match (&node.layout_mode, &node.position) {
                (Some(LayoutMode::Manual), Some(pos)) => (pos.clone(), LayoutMode::Manual),
                _ => (auto_pos, LayoutMode::Automatic),
            };

            let is_collapsed = self.collapsed_set.contains(node_id);
            let hidden_descendant_count = if is_collapsed {
                let mut v = HashSet::new();
                compute_total_descendants(node_id, self.children_map, self.desc_memo, &mut v)
            } else {
                0
            };

            self.out.push(PositionedNode {
                node_id: node.id.clone(),
                bounds: Rect::from_center(final_pos.x, final_pos.y, w, h),
                position: final_pos.clone(),
                side,
                is_detached,
                layout_mode: mode,
                hidden_descendant_count,
            });

            if is_collapsed {
                return;
            }

            if let Some(children) = self.children_map.get(node_id) {
                if children.is_empty() {
                    return;
                }
                let mut children_total_h = 0.0;
                for &child in children {
                    children_total_h += self
                        .height_memo
                        .get(child)
                        .copied()
                        .unwrap_or(self.config.node_height);
                }
                children_total_h +=
                    self.config.vertical_gap * (children.len().saturating_sub(1) as f64);

                let mut cursor_y = final_pos.y - children_total_h / 2.0;
                let my_outer_x = final_pos.x + dir * (w / 2.0);

                for &child in children {
                    let ch = self
                        .height_memo
                        .get(child)
                        .copied()
                        .unwrap_or(self.config.node_height);
                    self.place_branch(child, my_outer_x, cursor_y, side, is_detached);
                    cursor_y += ch + self.config.vertical_gap;
                }
            }
        }
    }

    // 1. Place primary root at (0, 0) and distribute Level-1 branches symmetrically right/left.
    let root_id = doc.root_node_id.as_str();
    if let Some(&root_node) = nodes_by_id.get(root_id) {
        let (root_w, root_h) = size_map
            .get(root_id)
            .copied()
            .unwrap_or((config.min_node_width, config.node_height));
        let (root_pos, root_mode) = match (&root_node.layout_mode, &root_node.position) {
            (Some(LayoutMode::Manual), Some(pos)) => (pos.clone(), LayoutMode::Manual),
            _ => (Position { x: 0.0, y: 0.0 }, LayoutMode::Automatic),
        };

        let root_collapsed = collapsed_set.contains(root_id);
        let root_hidden = if root_collapsed {
            compute_total_descendants(root_id, &children_map, &mut desc_memo, &mut visiting)
        } else {
            0
        };

        placed_ids.insert(root_id);
        positioned.push(PositionedNode {
            node_id: root_node.id.clone(),
            bounds: Rect::from_center(root_pos.x, root_pos.y, root_w, root_h),
            position: root_pos.clone(),
            side: RadialSide::Root,
            is_detached: false,
            layout_mode: root_mode,
            hidden_descendant_count: root_hidden,
        });

        if !root_collapsed && let Some(level1) = children_map.get(root_id) {
            for &child in level1 {
                subtree_height(
                    child,
                    &children_map,
                    &collapsed_set,
                    &size_map,
                    &mut height_memo,
                    &mut visiting,
                    config,
                );
            }

            let mut right_branches: Vec<&str> = Vec::new();
            let mut left_branches: Vec<&str> = Vec::new();
            let mut right_h = 0.0;
            let mut left_h = 0.0;

            for &child in level1 {
                let ch = height_memo
                    .get(child)
                    .copied()
                    .unwrap_or(config.node_height);
                if right_h <= left_h {
                    if !right_branches.is_empty() {
                        right_h += config.vertical_gap;
                    }
                    right_h += ch;
                    right_branches.push(child);
                } else {
                    if !left_branches.is_empty() {
                        left_h += config.vertical_gap;
                    }
                    left_h += ch;
                    left_branches.push(child);
                }
            }

            let mut placer = Placer {
                nodes_by_id: &nodes_by_id,
                children_map: &children_map,
                collapsed_set: &collapsed_set,
                size_map: &size_map,
                height_memo: &height_memo,
                desc_memo: &mut desc_memo,
                placed_ids: &mut placed_ids,
                out: &mut positioned,
                config,
            };

            let mut r_cursor = root_pos.y - right_h / 2.0;
            let right_edge = root_pos.x + root_w / 2.0;
            for branch in right_branches {
                let bh = height_memo
                    .get(branch)
                    .copied()
                    .unwrap_or(config.node_height);
                placer.place_branch(branch, right_edge, r_cursor, RadialSide::Right, false);
                r_cursor += bh + config.vertical_gap;
            }

            let mut l_cursor = root_pos.y - left_h / 2.0;
            let left_edge = root_pos.x - root_w / 2.0;
            for branch in left_branches {
                let bh = height_memo
                    .get(branch)
                    .copied()
                    .unwrap_or(config.node_height);
                placer.place_branch(branch, left_edge, l_cursor, RadialSide::Left, false);
                l_cursor += bh + config.vertical_gap;
            }
        }
    }

    // 2. Place detached branches cleanly below the main tree's vertical extent.
    if !doc.detached_root_ids.is_empty() {
        for det_id in &doc.detached_root_ids {
            subtree_height(
                det_id.as_str(),
                &children_map,
                &collapsed_set,
                &size_map,
                &mut height_memo,
                &mut visiting,
                config,
            );
        }

        let main_bottom = positioned
            .iter()
            .map(|n| n.bounds.y + n.bounds.height)
            .fold(0.0_f64, f64::max);

        let mut det_cursor_y = main_bottom + config.detached_gap;
        let mut placer = Placer {
            nodes_by_id: &nodes_by_id,
            children_map: &children_map,
            collapsed_set: &collapsed_set,
            size_map: &size_map,
            height_memo: &height_memo,
            desc_memo: &mut desc_memo,
            placed_ids: &mut placed_ids,
            out: &mut positioned,
            config,
        };

        for det_id in &doc.detached_root_ids {
            let dh = height_memo
                .get(det_id.as_str())
                .copied()
                .unwrap_or(config.node_height);
            placer.place_branch(
                det_id.as_str(),
                f64::NAN,
                det_cursor_y,
                RadialSide::Detached,
                true,
            );
            det_cursor_y += dh + config.vertical_gap * 2.0;
        }
    }

    RadialLayout { nodes: positioned }
}

pub fn compute_radial_layout(doc: &MapDocument, config: &LayoutConfig) -> RadialLayout {
    compute_radial_layout_inner(doc, config, true)
}

fn collect_subtree_ids(doc: &MapDocument, root_id: &str) -> HashSet<String> {
    let children_map = build_children_map(doc);
    let mut visited = HashSet::new();
    let mut stack = vec![root_id];
    while let Some(curr) = stack.pop() {
        if !visited.insert(curr.to_string()) {
            continue;
        }
        if let Some(children) = children_map.get(curr) {
            for &child in children {
                stack.push(child);
            }
        }
    }
    visited
}

pub fn move_node_position(
    doc: &mut MapDocument,
    node_id: &str,
    dx: f64,
    dy: f64,
    config: &LayoutConfig,
) -> Result<(), OpsError> {
    if !doc.nodes.iter().any(|n| n.id == node_id) {
        return Err(OpsError::NodeNotFound(node_id.to_string()));
    }

    // Compute uncollapsed layout first so even collapsed descendants translate rigidly.
    let full_layout = compute_radial_layout_inner(doc, config, false);
    let pos_by_id: HashMap<String, Position> = full_layout
        .nodes
        .into_iter()
        .map(|n| (n.node_id, n.position))
        .collect();

    let subtree = collect_subtree_ids(doc, node_id);
    for node in &mut doc.nodes {
        if subtree.contains(&node.id)
            && let Some(curr) = pos_by_id.get(&node.id)
        {
            node.position = Some(Position {
                x: curr.x + dx,
                y: curr.y + dy,
            });
            node.layout_mode = Some(LayoutMode::Manual);
        }
    }

    Ok(())
}

fn maximal_manual_roots(doc: &MapDocument) -> Vec<String> {
    let manual_set: HashSet<&str> = doc
        .nodes
        .iter()
        .filter(|n| n.layout_mode == Some(LayoutMode::Manual) && n.position.is_some())
        .map(|n| n.id.as_str())
        .collect();

    let mut parent_map: HashMap<&str, &str> = HashMap::new();
    for edge in &doc.edges {
        if let Edge::Child { source, target, .. } = edge {
            parent_map.insert(target.as_str(), source.as_str());
        }
    }

    doc.nodes
        .iter()
        .filter(|n| {
            let id = n.id.as_str();
            if !manual_set.contains(id) {
                return false;
            }
            let mut cursor = parent_map.get(id).copied();
            let mut guard = HashSet::new();
            while let Some(p) = cursor {
                if !guard.insert(p) {
                    break;
                }
                if manual_set.contains(p) {
                    return false;
                }
                cursor = parent_map.get(p).copied();
            }
            true
        })
        .map(|n| n.id.clone())
        .collect()
}

fn minimum_separation_delta(moving: &Rect, obstacle: &Rect, padding: f64) -> (f64, f64) {
    let push_down = (obstacle.y + obstacle.height + padding) - moving.y;
    let push_up = -((moving.y + moving.height + padding) - obstacle.y);
    let push_right = (obstacle.x + obstacle.width + padding) - moving.x;
    let push_left = -((moving.x + moving.width + padding) - obstacle.x);

    let candidates = [
        (0.0, push_down),
        (0.0, push_up),
        (push_right, 0.0),
        (push_left, 0.0),
    ];

    candidates
        .into_iter()
        .min_by(|a, b| {
            let da = a.0.abs() + a.1.abs();
            let db = b.0.abs() + b.1.abs();
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap_or((0.0, push_down))
}

/// Nudges manually positioned subtrees rigidly whenever they overlap other visible nodes.
pub fn resolve_manual_collisions(doc: &mut MapDocument, config: &LayoutConfig) -> usize {
    let manual_roots = maximal_manual_roots(doc);
    if manual_roots.is_empty() {
        return 0;
    }

    let subtrees: HashMap<String, HashSet<String>> = manual_roots
        .iter()
        .map(|root| (root.clone(), collect_subtree_ids(doc, root)))
        .collect();

    let mut nudged: HashSet<String> = HashSet::new();
    const MAX_ITERS: usize = 32;

    for _ in 0..MAX_ITERS {
        let layout = compute_radial_layout(doc, config);
        let mut any_moved = false;

        for m_root in &manual_roots {
            let subtree_set = &subtrees[m_root];
            let mut chosen_delta: Option<(f64, f64)> = None;

            'collision_search: for a in &layout.nodes {
                if !subtree_set.contains(&a.node_id) {
                    continue;
                }
                for b in &layout.nodes {
                    if subtree_set.contains(&b.node_id) {
                        continue;
                    }
                    if a.bounds.intersects(&b.bounds, config.collision_padding) {
                        chosen_delta = Some(minimum_separation_delta(
                            &a.bounds,
                            &b.bounds,
                            config.collision_padding + 2.0,
                        ));
                        break 'collision_search;
                    }
                }
            }

            if let Some((dx, dy)) = chosen_delta
                && (dx.abs() > 1e-6 || dy.abs() > 1e-6)
                && move_node_position(doc, m_root, dx, dy, config).is_ok()
            {
                nudged.insert(m_root.clone());
                any_moved = true;
                break;
            }
        }

        if !any_moved {
            break;
        }
    }

    nudged.len()
}

pub fn reapply_automatic_layout(doc: &mut MapDocument) {
    for node in &mut doc.nodes {
        node.position = None;
        node.layout_mode = Some(LayoutMode::Automatic);
    }
}

pub fn set_node_collapsed(
    doc: &mut MapDocument,
    node_id: &str,
    collapsed: bool,
) -> Result<(), OpsError> {
    if !doc.nodes.iter().any(|n| n.id == node_id) {
        return Err(OpsError::NodeNotFound(node_id.to_string()));
    }

    let view = doc.view.get_or_insert_with(ViewState::default);
    let list = view.collapsed_node_ids.get_or_insert_with(Vec::new);
    if collapsed {
        if !list.iter().any(|id| id == node_id) {
            list.push(node_id.to_string());
        }
    } else {
        list.retain(|id| id != node_id);
    }

    Ok(())
}

pub fn compute_fit_viewport(
    layout: &RadialLayout,
    viewport_width: f64,
    viewport_height: f64,
    padding: f64,
) -> ViewportTransform {
    if layout.nodes.is_empty() {
        return ViewportTransform {
            zoom: 1.0,
            viewport: Position {
                x: viewport_width / 2.0,
                y: viewport_height / 2.0,
            },
        };
    }

    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for node in &layout.nodes {
        min_x = min_x.min(node.bounds.x);
        max_x = max_x.max(node.bounds.x + node.bounds.width);
        min_y = min_y.min(node.bounds.y);
        max_y = max_y.max(node.bounds.y + node.bounds.height);
    }

    let content_w = (max_x - min_x).max(1.0);
    let content_h = (max_y - min_y).max(1.0);
    let avail_w = (viewport_width - padding * 2.0).max(1.0);
    let avail_h = (viewport_height - padding * 2.0).max(1.0);

    let zoom = (avail_w / content_w)
        .min(avail_h / content_h)
        .clamp(MIN_ZOOM, MAX_ZOOM);

    let mid_x = (min_x + max_x) / 2.0;
    let mid_y = (min_y + max_y) / 2.0;

    ViewportTransform {
        zoom,
        viewport: Position {
            x: viewport_width / 2.0 - mid_x * zoom,
            y: viewport_height / 2.0 - mid_y * zoom,
        },
    }
}

pub fn compute_focus_viewport(
    layout: &RadialLayout,
    node_id: &str,
    viewport_width: f64,
    viewport_height: f64,
    zoom: f64,
) -> Option<ViewportTransform> {
    let target = layout.node(node_id)?;
    let clamped_zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);

    Some(ViewportTransform {
        zoom: clamped_zoom,
        viewport: Position {
            x: viewport_width / 2.0 - target.position.x * clamped_zoom,
            y: viewport_height / 2.0 - target.position.y * clamped_zoom,
        },
    })
}

pub fn query_visible_in_rect<'a>(
    doc: &'a MapDocument,
    layout: &'a RadialLayout,
    world_rect: &Rect,
) -> CulledView<'a> {
    let mut visible_nodes = Vec::new();
    let mut visible_ids: HashSet<&'a str> = HashSet::new();

    for node in &layout.nodes {
        if node.bounds.intersects(world_rect, 0.0) {
            visible_ids.insert(node.node_id.as_str());
            visible_nodes.push(node);
        }
    }

    let mut child_edges = Vec::new();
    for edge in &doc.edges {
        if let Edge::Child { source, target, .. } = edge
            && (visible_ids.contains(source.as_str()) || visible_ids.contains(target.as_str()))
        {
            child_edges.push((source.as_str(), target.as_str()));
        }
    }

    CulledView {
        nodes: visible_nodes,
        child_edges,
    }
}
