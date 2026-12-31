//! Map Library folder management (Documents\EssayMap + custom local folders + recents) (M6 TDD stub).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const DEFAULT_MAX_RECENTS: usize = 20;

#[derive(Debug, Error)]
pub enum LibraryError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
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
        todo!("M6 TDD: implement LibraryConfig::all_folders after Red-phase verification")
    }

    pub fn add_custom_folder(&mut self, _folder: impl Into<PathBuf>) -> bool {
        todo!("M6 TDD: implement LibraryConfig::add_custom_folder after Red-phase verification")
    }

    pub fn remove_custom_folder(&mut self, _folder: &Path) -> bool {
        todo!("M6 TDD: implement LibraryConfig::remove_custom_folder after Red-phase verification")
    }

    pub fn record_recent_file(&mut self, _path: impl Into<PathBuf>) {
        todo!("M6 TDD: implement LibraryConfig::record_recent_file after Red-phase verification")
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

pub fn scan_library(_config: &LibraryConfig) -> Result<Vec<LibraryMapEntry>, LibraryError> {
    todo!("M6 TDD: implement scan_library after Red-phase verification")
}

pub fn save_library_config(_config: &LibraryConfig, _path: &Path) -> Result<(), LibraryError> {
    todo!("M6 TDD: implement save_library_config after Red-phase verification")
}

pub fn load_library_config(_path: &Path) -> Result<LibraryConfig, LibraryError> {
    todo!("M6 TDD: implement load_library_config after Red-phase verification")
}
