//! Local version history with close-time & manual snapshots, SHA-256 deduplicated blobs, and pre-restore safety.

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

use crate::model::MapDocument;
use crate::rich_content::compute_sha256_hex;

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

fn current_utc_rfc3339() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string())
}

fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), VersionError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let tmp_path = path.with_extension("tmp");
    {
        let mut tmp_file = File::create(&tmp_path)?;
        tmp_file.write_all(bytes)?;
        tmp_file.sync_all()?;
    }
    fs::rename(&tmp_path, path)?;
    Ok(())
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

    fn index_path(&self, doc_id: &str) -> PathBuf {
        self.doc_dir(doc_id).join("index.json")
    }

    fn snapshot_path(&self, doc_id: &str, version_id: &str) -> PathBuf {
        self.doc_dir(doc_id)
            .join("snapshots")
            .join(format!("{version_id}.json"))
    }

    pub fn record_version(
        &self,
        doc_id: &str,
        doc: &MapDocument,
        assets: &BTreeMap<String, Vec<u8>>,
        trigger: VersionTrigger,
        label: Option<String>,
    ) -> Result<Option<VersionEntry>, VersionError> {
        let map_json = doc.to_json_string_pretty()?;
        let map_hash = compute_sha256_hex(map_json.as_bytes());

        let mut index = self.list_versions(doc_id)?;
        if trigger == VersionTrigger::Close
            && index.last().is_some_and(|last| last.map_hash == map_hash)
        {
            return Ok(None);
        }

        let blobs_dir = self.blobs_dir(doc_id);
        fs::create_dir_all(&blobs_dir)?;

        let referenced_paths: HashSet<&str> = doc
            .nodes
            .iter()
            .filter_map(|node| node.attachments.as_deref())
            .flatten()
            .map(|att| att.asset_path.as_str())
            .collect();

        let mut asset_hashes = BTreeMap::new();
        for (asset_path, bytes) in assets {
            if !referenced_paths.contains(asset_path.as_str()) {
                continue;
            }
            let blob_hash = compute_sha256_hex(bytes);
            let blob_path = blobs_dir.join(&blob_hash);
            if !blob_path.exists() {
                atomic_write_bytes(&blob_path, bytes)?;
            }
            asset_hashes.insert(asset_path.clone(), blob_hash);
        }

        let version_id = format!("v_{}", Uuid::new_v4().simple());
        let snap_path = self.snapshot_path(doc_id, &version_id);
        atomic_write_bytes(&snap_path, map_json.as_bytes())?;

        let trimmed_label = label
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());

        let entry = VersionEntry {
            version_id,
            timestamp: current_utc_rfc3339(),
            trigger,
            label: trimmed_label,
            map_hash,
            node_count: doc.nodes.len(),
            asset_hashes,
        };

        index.push(entry.clone());

        while index.len() > self.max_versions {
            let evicted = index.remove(0);
            let evicted_snap = self.snapshot_path(doc_id, &evicted.version_id);
            let _ = fs::remove_file(&evicted_snap);
        }

        // Garbage-collect unreferenced blobs safely.
        let retained_hashes: HashSet<&str> = index
            .iter()
            .flat_map(|item| item.asset_hashes.values().map(String::as_str))
            .collect();

        if let Ok(read_dir) = fs::read_dir(&blobs_dir) {
            for blob_entry in read_dir.flatten() {
                let name = blob_entry.file_name();
                if let Some(hash_str) = name.to_str()
                    && !retained_hashes.contains(hash_str)
                {
                    let _ = fs::remove_file(blob_entry.path());
                }
            }
        }

        let index_bytes = serde_json::to_vec_pretty(&index)?;
        atomic_write_bytes(&self.index_path(doc_id), &index_bytes)?;

        Ok(Some(entry))
    }

    pub fn list_versions(&self, doc_id: &str) -> Result<Vec<VersionEntry>, VersionError> {
        let path = self.index_path(doc_id);
        if !path.is_file() {
            return Ok(Vec::new());
        }
        let raw = fs::read_to_string(path)?;
        let entries: Vec<VersionEntry> = serde_json::from_str(&raw)?;
        Ok(entries)
    }

    pub fn restore_version(
        &self,
        doc_id: &str,
        version_id: &str,
        current_doc: Option<(&MapDocument, &BTreeMap<String, Vec<u8>>)>,
    ) -> Result<RestoredVersion, VersionError> {
        let index = self.list_versions(doc_id)?;
        let entry = index
            .into_iter()
            .find(|item| item.version_id == version_id)
            .ok_or_else(|| VersionError::VersionNotFound(version_id.to_string()))?;

        let snap_raw = fs::read_to_string(self.snapshot_path(doc_id, version_id))?;
        let document: MapDocument = serde_json::from_str(&snap_raw)?;

        let blobs_dir = self.blobs_dir(doc_id);
        let mut assets = BTreeMap::new();
        for (asset_path, blob_hash) in &entry.asset_hashes {
            let blob_path = blobs_dir.join(blob_hash);
            if blob_path.is_file() {
                assets.insert(asset_path.clone(), fs::read(blob_path)?);
            }
        }

        let pre_restore_snapshot = if let Some((curr_doc, curr_assets)) = current_doc {
            self.record_version(
                doc_id,
                curr_doc,
                curr_assets,
                VersionTrigger::PreRestore,
                Some("Automatic safety snapshot before restore".to_string()),
            )?
        } else {
            None
        };

        Ok(RestoredVersion {
            entry,
            document,
            assets,
            pre_restore_snapshot,
        })
    }
}

pub fn default_versions_dir(local_app_data: &Path) -> PathBuf {
    local_app_data.join("EssayMap").join("versions")
}
