//! Map Library folder management (Documents\EssayMap + custom local folders + recents).

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::package::load_package;

pub const DEFAULT_MAX_RECENTS: usize = 20;

#[derive(Debug, Error)]
pub enum LibraryError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

fn normalise_path_key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryConfig {
    pub default_folder: PathBuf,
    pub custom_folders: Vec<PathBuf>,
    pub recent_files: Vec<PathBuf>,
}

impl LibraryConfig {
    pub fn with_default_folder(default_folder: impl Into<PathBuf>) -> Self {
        Self {
            default_folder: default_folder.into(),
            custom_folders: Vec::new(),
            recent_files: Vec::new(),
        }
    }

    pub fn all_folders(&self) -> Vec<PathBuf> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for folder in std::iter::once(&self.default_folder).chain(self.custom_folders.iter()) {
            let key = normalise_path_key(folder);
            if !key.is_empty() && seen.insert(key) {
                out.push(folder.clone());
            }
        }
        out
    }

    pub fn add_custom_folder(&mut self, folder: impl Into<PathBuf>) -> bool {
        let candidate = folder.into();
        let key = normalise_path_key(&candidate);
        if key.is_empty() || key == normalise_path_key(&self.default_folder) {
            return false;
        }
        if self
            .custom_folders
            .iter()
            .any(|existing| normalise_path_key(existing) == key)
        {
            return false;
        }
        self.custom_folders.push(candidate);
        true
    }

    pub fn remove_custom_folder(&mut self, folder: &Path) -> bool {
        let key = normalise_path_key(folder);
        if key == normalise_path_key(&self.default_folder) {
            return false;
        }
        let before = self.custom_folders.len();
        self.custom_folders
            .retain(|existing| normalise_path_key(existing) != key);
        self.custom_folders.len() < before
    }

    pub fn record_recent_file(&mut self, path: impl Into<PathBuf>) {
        let candidate = path.into();
        let key = normalise_path_key(&candidate);
        if key.is_empty() {
            return;
        }
        self.recent_files
            .retain(|existing| normalise_path_key(existing) != key);
        self.recent_files.insert(0, candidate);
        self.recent_files.truncate(DEFAULT_MAX_RECENTS);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryMapEntry {
    pub doc_id: String,
    pub title: String,
    pub path: PathBuf,
    pub node_count: usize,
    pub saved_at: String,
}

pub fn default_library_folder(documents_dir: &Path) -> PathBuf {
    documents_dir.join("EssayMap")
}

pub fn scan_library(config: &LibraryConfig) -> Result<Vec<LibraryMapEntry>, LibraryError> {
    let mut entries = Vec::new();
    let mut seen_paths = HashSet::new();

    for folder in config.all_folders() {
        if !folder.is_dir() {
            continue;
        }
        for dir_entry in fs::read_dir(&folder)? {
            let dir_entry = dir_entry?;
            let path = dir_entry.path();
            let is_essaymap = path.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("essaymap"));
            if !is_essaymap {
                continue;
            }
            let key = normalise_path_key(&path);
            if !seen_paths.insert(key) {
                continue;
            }
            if let Ok(loaded) = load_package(&path) {
                entries.push(LibraryMapEntry {
                    doc_id: loaded.metadata.doc_id,
                    title: loaded.metadata.title,
                    path,
                    node_count: loaded.metadata.node_count,
                    saved_at: loaded.metadata.saved_at,
                });
            }
        }
    }

    entries.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    Ok(entries)
}

pub fn save_library_config(config: &LibraryConfig, path: &Path) -> Result<(), LibraryError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let tmp_path = path.with_extension("json.tmp");
    let payload = serde_json::to_vec_pretty(config)?;
    {
        let mut tmp_file = File::create(&tmp_path)?;
        tmp_file.write_all(&payload)?;
        tmp_file.sync_all()?;
    }
    fs::rename(&tmp_path, path)?;
    Ok(())
}

pub fn load_library_config(path: &Path) -> Result<LibraryConfig, LibraryError> {
    let raw = fs::read_to_string(path)?;
    let config: LibraryConfig = serde_json::from_str(&raw)?;
    Ok(config)
}
