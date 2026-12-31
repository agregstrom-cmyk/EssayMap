//! Persistent workspace preferences, accessible font/theme config, and customisable keyboard shortcuts (M4 TDD stub).

use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const DEFAULT_FALLBACK_FONT: &str = "Segoe UI";
pub const OPEN_DYSLEXIC_FONT: &str = "OpenDyslexic";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
    HighContrast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ViewPreference {
    #[default]
    Map,
    Outline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShortcutContext {
    Global,
    MapView,
    OutlineView,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShortcutAction {
    NewMap,
    OpenMap,
    SaveMap,
    CloseTab,
    NextTab,
    PreviousTab,
    AddChild,
    AddSibling,
    AddParent,
    EditNode,
    CommitEdit,
    CancelEdit,
    Indent,
    Outdent,
    MoveSiblingUp,
    MoveSiblingDown,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
    Find,
    ToggleView,
    ZoomIn,
    ZoomOut,
    FitMap,
    DisconnectBranch,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutBinding {
    pub action: ShortcutAction,
    pub context: ShortcutContext,
    pub keys: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{message}")]
pub struct ShortcutConflict {
    pub action: ShortcutAction,
    pub conflicting_action: ShortcutAction,
    pub keys: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutRegistry {
    pub bindings: Vec<ShortcutBinding>,
}

impl Default for ShortcutRegistry {
    fn default() -> Self {
        todo!("M4 TDD: implement ShortcutRegistry::default after Red-phase verification")
    }
}

impl ShortcutRegistry {
    pub fn binding_for(&self, _action: ShortcutAction) -> Option<&ShortcutBinding> {
        todo!("M4 TDD: implement ShortcutRegistry::binding_for after Red-phase verification")
    }

    pub fn rebind(
        &mut self,
        _action: ShortcutAction,
        _new_keys: impl Into<String>,
    ) -> Result<(), ShortcutConflict> {
        todo!("M4 TDD: implement ShortcutRegistry::rebind after Red-phase verification")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppPreferences {
    pub theme: ThemeMode,
    pub content_font: String,
    pub fallback_font: String,
    pub text_scale_percent: u16,
    pub delete_confirm_threshold: usize,
    pub inspector_open: bool,
    pub tab_strip_expanded: bool,
    pub default_view_mode: ViewPreference,
    pub window_width: u32,
    pub window_height: u32,
    pub shortcuts: ShortcutRegistry,
}

impl Default for AppPreferences {
    fn default() -> Self {
        todo!("M4 TDD: implement AppPreferences::default after Red-phase verification")
    }
}

impl AppPreferences {
    pub fn set_content_font(&mut self, _font: impl Into<String>) {
        todo!("M4 TDD: implement AppPreferences::set_content_font after Red-phase verification")
    }
}

#[derive(Debug, Error)]
pub enum PreferencesError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

pub fn save_preferences(_prefs: &AppPreferences, _path: &Path) -> Result<(), PreferencesError> {
    todo!("M4 TDD: implement save_preferences after Red-phase verification")
}

pub fn load_preferences(_path: &Path) -> Result<AppPreferences, PreferencesError> {
    todo!("M4 TDD: implement load_preferences after Red-phase verification")
}
