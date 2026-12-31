//! Local version history with close-time & manual snapshots, SHA-256 deduplicated blobs, and pre-restore safety (M6 TDD stub).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::MapDocument;

pub const DEFAULT_MAX_VERSIONS: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VersionTrigger {
    Close,
    Manual,
    PreRestore,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionEntry {
    pub version_id: String,
    pub timestamp: String,
    pub trigger: VersionTrigger,
    pub label: Option<String>,
    pub map_hash: String,
    pub node_count: usize,
    pub asset_hashes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RestoredVersion {
    pub entry: VersionEntry,
    pub document: MapDocument,
    pub assets: BTreeMap<String, Vec<u8>>,
    pub pre_restore_snapshot: Option<VersionEntry>,
}

#[derive(Debug, Error)]
pub enum VersionError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("version not found: {0}")]
    VersionNotFound(String),
}

#[derive(Debug, Clone)]
pub struct VersionStore {
    pub versions_root: PathBuf,
    pub max_versions: usize,
}

impl VersionStore {
    pub fn new(versions_root: impl Into<PathBuf>, max_versions: usize) -> Self {
        Self {
            versions_root: versions_root.into(),
            max_versions: max_versions.max(1),
        }
    }

    pub fn doc_dir(&self, doc_id: &str) -> PathBuf {
        self.versions_root.join(doc_id)
    }

    pub fn blobs_dir(&self, doc_id: &str) -> PathBuf {
        self.doc_dir(doc_id).join("blobs")
    }

    pub fn record_version(
        &self,
        _doc_id: &str,
        _doc: &MapDocument,
        _assets: &BTreeMap<String, Vec<u8>>,
        _trigger: VersionTrigger,
        _label: Option<String>,
    ) -> Result<Option<VersionEntry>, VersionError> {
        todo!("M6 TDD: implement VersionStore::record_version after Red-phase verification")
    }

    pub fn list_versions(&self, _doc_id: &str) -> Result<Vec<VersionEntry>, VersionError> {
        todo!("M6 TDD: implement VersionStore::list_versions after Red-phase verification")
    }

    pub fn restore_version(
        &self,
        _doc_id: &str,
        _version_id: &str,
        _current_doc: Option<(&MapDocument, &BTreeMap<String, Vec<u8>>)>,
    ) -> Result<RestoredVersion, VersionError> {
        todo!("M6 TDD: implement VersionStore::restore_version after Red-phase verification")
    }
}

pub fn default_versions_dir(local_app_data: &Path) -> PathBuf {
    local_app_data.join("EssayMap").join("versions")
}
