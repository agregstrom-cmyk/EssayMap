//! Persistent workspace preferences, accessible font/theme config, and customisable keyboard shortcuts.

use std::fs::{self, File};
use std::io::Write;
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

impl ShortcutContext {
    fn overlaps(self, other: Self) -> bool {
        self == other || self == Self::Global || other == Self::Global
    }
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

impl ShortcutAction {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::NewMap => "New map",
            Self::OpenMap => "Open map",
            Self::SaveMap => "Save",
            Self::CloseTab => "Close map tab",
            Self::NextTab => "Next tab",
            Self::PreviousTab => "Previous tab",
            Self::AddChild => "Add child",
            Self::AddSibling => "Add sibling",
            Self::AddParent => "Add parent",
            Self::EditNode => "Edit node",
            Self::CommitEdit => "Commit edit",
            Self::CancelEdit => "Cancel edit",
            Self::Indent => "Indent",
            Self::Outdent => "Outdent",
            Self::MoveSiblingUp => "Move sibling up",
            Self::MoveSiblingDown => "Move sibling down",
            Self::Copy => "Copy",
            Self::Cut => "Cut",
            Self::Paste => "Paste",
            Self::Undo => "Undo",
            Self::Redo => "Redo",
            Self::Find => "Find",
            Self::ToggleView => "Switch view",
            Self::ZoomIn => "Zoom in",
            Self::ZoomOut => "Zoom out",
            Self::FitMap => "Fit map",
            Self::DisconnectBranch => "Disconnect branch",
        }
    }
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

fn normalise_key_combo(raw: &str) -> String {
    raw.split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            let lower = part.to_ascii_lowercase();
            match lower.as_str() {
                "ctrl" | "control" => "Ctrl".to_string(),
                "shift" => "Shift".to_string(),
                "alt" => "Alt".to_string(),
                "meta" | "cmd" | "win" => "Meta".to_string(),
                "tab" => "Tab".to_string(),
                "enter" | "return" => "Enter".to_string(),
                "esc" | "escape" => "Escape".to_string(),
                "plus" | "+" | "=" => "Plus".to_string(),
                "minus" | "-" => "Minus".to_string(),
                "up" | "arrowup" => "Up".to_string(),
                "down" | "arrowdown" => "Down".to_string(),
                "left" | "arrowleft" => "Left".to_string(),
                "right" | "arrowright" => "Right".to_string(),
                "delete" | "del" => "Delete".to_string(),
                "insert" | "ins" => "Insert".to_string(),
                _ if part.len() == 1 => part.to_ascii_uppercase(),
                _ if lower.starts_with('f') && lower[1..].chars().all(|c| c.is_ascii_digit()) => {
                    lower.to_ascii_uppercase()
                }
                _ => {
                    let mut chars = part.chars();
                    match chars.next() {
                        Some(first) => {
                            let mut s = first.to_uppercase().to_string();
                            s.push_str(chars.as_str());
                            s
                        }
                        None => String::new(),
                    }
                }
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

impl Default for ShortcutRegistry {
    fn default() -> Self {
        let entries = [
            (ShortcutAction::NewMap, ShortcutContext::Global, "Ctrl+N"),
            (ShortcutAction::OpenMap, ShortcutContext::Global, "Ctrl+O"),
            (ShortcutAction::SaveMap, ShortcutContext::Global, "Ctrl+S"),
            (ShortcutAction::CloseTab, ShortcutContext::Global, "Ctrl+W"),
            (ShortcutAction::NextTab, ShortcutContext::Global, "Ctrl+Tab"),
            (
                ShortcutAction::PreviousTab,
                ShortcutContext::Global,
                "Ctrl+Shift+Tab",
            ),
            (ShortcutAction::AddChild, ShortcutContext::MapView, "Tab"),
            (ShortcutAction::AddSibling, ShortcutContext::Global, "Enter"),
            (
                ShortcutAction::AddParent,
                ShortcutContext::MapView,
                "Shift+Tab",
            ),
            (ShortcutAction::EditNode, ShortcutContext::Global, "F2"),
            (
                ShortcutAction::CommitEdit,
                ShortcutContext::Global,
                "Ctrl+Enter",
            ),
            (
                ShortcutAction::CancelEdit,
                ShortcutContext::Global,
                "Escape",
            ),
            (ShortcutAction::Indent, ShortcutContext::OutlineView, "Tab"),
            (
                ShortcutAction::Outdent,
                ShortcutContext::OutlineView,
                "Shift+Tab",
            ),
            (
                ShortcutAction::MoveSiblingUp,
                ShortcutContext::Global,
                "Alt+Up",
            ),
            (
                ShortcutAction::MoveSiblingDown,
                ShortcutContext::Global,
                "Alt+Down",
            ),
            (ShortcutAction::Copy, ShortcutContext::Global, "Ctrl+C"),
            (ShortcutAction::Cut, ShortcutContext::Global, "Ctrl+X"),
            (ShortcutAction::Paste, ShortcutContext::Global, "Ctrl+V"),
            (ShortcutAction::Undo, ShortcutContext::Global, "Ctrl+Z"),
            (ShortcutAction::Redo, ShortcutContext::Global, "Ctrl+Y"),
            (ShortcutAction::Find, ShortcutContext::Global, "Ctrl+F"),
            (
                ShortcutAction::ToggleView,
                ShortcutContext::Global,
                "Ctrl+Shift+O",
            ),
            (ShortcutAction::ZoomIn, ShortcutContext::Global, "Ctrl+Plus"),
            (
                ShortcutAction::ZoomOut,
                ShortcutContext::Global,
                "Ctrl+Minus",
            ),
            (ShortcutAction::FitMap, ShortcutContext::Global, "Ctrl+0"),
            (
                ShortcutAction::DisconnectBranch,
                ShortcutContext::Global,
                "Ctrl+Shift+D",
            ),
        ];

        Self {
            bindings: entries
                .into_iter()
                .map(|(action, context, keys)| ShortcutBinding {
                    action,
                    context,
                    keys: keys.to_string(),
                })
                .collect(),
        }
    }
}

impl ShortcutRegistry {
    pub fn binding_for(&self, action: ShortcutAction) -> Option<&ShortcutBinding> {
        self.bindings
            .iter()
            .find(|binding| binding.action == action)
    }

    pub fn rebind(
        &mut self,
        action: ShortcutAction,
        new_keys: impl Into<String>,
    ) -> Result<(), ShortcutConflict> {
        let normalised = normalise_key_combo(&new_keys.into());
        let target_context = self
            .binding_for(action)
            .map(|binding| binding.context)
            .unwrap_or(ShortcutContext::Global);

        if let Some(conflict) = self.bindings.iter().find(|other| {
            other.action != action
                && other.context.overlaps(target_context)
                && normalise_key_combo(&other.keys).eq_ignore_ascii_case(&normalised)
        }) {
            return Err(ShortcutConflict {
                action,
                conflicting_action: conflict.action,
                keys: normalised.clone(),
                message: format!(
                    "Shortcut conflict: {normalised} is already assigned to {}.",
                    conflict.action.display_name()
                ),
            });
        }

        if let Some(existing) = self
            .bindings
            .iter_mut()
            .find(|binding| binding.action == action)
        {
            existing.keys = normalised;
        } else {
            self.bindings.push(ShortcutBinding {
                action,
                context: target_context,
                keys: normalised,
            });
        }

        Ok(())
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
        Self {
            theme: ThemeMode::Light,
            content_font: DEFAULT_FALLBACK_FONT.to_string(),
            fallback_font: DEFAULT_FALLBACK_FONT.to_string(),
            text_scale_percent: 100,
            delete_confirm_threshold: 1,
            inspector_open: true,
            tab_strip_expanded: true,
            default_view_mode: ViewPreference::Map,
            window_width: 1280,
            window_height: 800,
            shortcuts: ShortcutRegistry::default(),
        }
    }
}

impl AppPreferences {
    pub fn set_content_font(&mut self, font: impl Into<String>) {
        let trimmed = font.into().trim().to_string();
        if trimmed.is_empty() {
            self.content_font = DEFAULT_FALLBACK_FONT.to_string();
        } else {
            self.content_font = trimmed;
        }
        if self.fallback_font.trim().is_empty() {
            self.fallback_font = DEFAULT_FALLBACK_FONT.to_string();
        }
    }
}

#[derive(Debug, Error)]
pub enum PreferencesError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

pub fn save_preferences(prefs: &AppPreferences, path: &Path) -> Result<(), PreferencesError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let tmp_path = path.with_extension("json.tmp");
    let payload = serde_json::to_vec_pretty(prefs)?;

    {
        let mut tmp_file = File::create(&tmp_path)?;
        tmp_file.write_all(&payload)?;
        tmp_file.sync_all()?;
    }

    fs::rename(&tmp_path, path)?;
    Ok(())
}

pub fn load_preferences(path: &Path) -> Result<AppPreferences, PreferencesError> {
    let raw = fs::read_to_string(path)?;
    let prefs = serde_json::from_str(&raw)?;
    Ok(prefs)
}
