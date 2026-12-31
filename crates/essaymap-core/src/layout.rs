//! Balanced radial auto-layout, rigid subtree drag, collision nudging, and viewport culling (M3 TDD stub).

use serde::{Deserialize, Serialize};

use crate::model::{LayoutMode, MapDocument, Position};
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

pub fn compute_radial_layout(_doc: &MapDocument, _config: &LayoutConfig) -> RadialLayout {
    todo!("M3 TDD: implement compute_radial_layout after Red-phase verification")
}

pub fn move_node_position(
    _doc: &mut MapDocument,
    _node_id: &str,
    _dx: f64,
    _dy: f64,
    _config: &LayoutConfig,
) -> Result<(), OpsError> {
    todo!("M3 TDD: implement move_node_position after Red-phase verification")
}

pub fn resolve_manual_collisions(_doc: &mut MapDocument, _config: &LayoutConfig) -> usize {
    todo!("M3 TDD: implement resolve_manual_collisions after Red-phase verification")
}

pub fn reapply_automatic_layout(_doc: &mut MapDocument) {
    todo!("M3 TDD: implement reapply_automatic_layout after Red-phase verification")
}

pub fn set_node_collapsed(
    _doc: &mut MapDocument,
    _node_id: &str,
    _collapsed: bool,
) -> Result<(), OpsError> {
    todo!("M3 TDD: implement set_node_collapsed after Red-phase verification")
}

pub fn compute_fit_viewport(
    _layout: &RadialLayout,
    _viewport_width: f64,
    _viewport_height: f64,
    _padding: f64,
) -> ViewportTransform {
    todo!("M3 TDD: implement compute_fit_viewport after Red-phase verification")
}

pub fn compute_focus_viewport(
    _layout: &RadialLayout,
    _node_id: &str,
    _viewport_width: f64,
    _viewport_height: f64,
    _zoom: f64,
) -> Option<ViewportTransform> {
    todo!("M3 TDD: implement compute_focus_viewport after Red-phase verification")
}

pub fn query_visible_in_rect<'a>(
    _doc: &'a MapDocument,
    _layout: &'a RadialLayout,
    _world_rect: &Rect,
) -> CulledView<'a> {
    todo!("M3 TDD: implement query_visible_in_rect after Red-phase verification")
}
