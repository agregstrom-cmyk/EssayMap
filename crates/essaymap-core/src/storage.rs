//! Live atomic autosave, previous-save backups, external-modification conflict checks, and crash recovery.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::model::MapDocument;
use crate::package::{PackageError, PackageMetadata, SaveOptions, save_package_with_assets};
use crate::rich_content::compute_sha256_hex;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("package error: {0}")]
    Package(#[from] PackageError),
    #[error("file '{path}' was modified externally since the last save")]
    ExternalModificationDetected { path: PathBuf },
    #[error("recovery entry not found for document '{0}'")]
    RecoveryNotFound(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryEntry {
    pub doc_id: String,
    pub title: String,
    pub saved_at: String,
    pub original_path: Option<PathBuf>,
    pub document: MapDocument,
}

fn current_utc_rfc3339() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string())
}

fn file_sha256(path: &Path) -> Result<String, StorageError> {
    let bytes = fs::read(path)?;
    Ok(compute_sha256_hex(&bytes))
}

#[derive(Debug, Clone)]
pub struct AutosaveSession {
    pub doc_id: String,
    pub target_path: PathBuf,
    pub recovery_root: PathBuf,
    pub last_known_sha256: Option<String>,
}

impl AutosaveSession {
    pub fn new(
        doc_id: impl Into<String>,
        target_path: impl Into<PathBuf>,
        recovery_root: impl Into<PathBuf>,
    ) -> Self {
        Self {
            doc_id: doc_id.into(),
            target_path: target_path.into(),
            recovery_root: recovery_root.into(),
            last_known_sha256: None,
        }
    }

    pub fn backup_path(&self) -> PathBuf {
        self.recovery_root
            .join(&self.doc_id)
            .join("previous.essaymap.bak")
    }

    pub fn save(
        &mut self,
        doc: &MapDocument,
        assets: &BTreeMap<String, Vec<u8>>,
    ) -> Result<PackageMetadata, StorageError> {
        if let Some(expected_hash) = &self.last_known_sha256
            && self.target_path.exists()
        {
            let disk_hash = file_sha256(&self.target_path)?;
            if disk_hash != *expected_hash {
                return Err(StorageError::ExternalModificationDetected {
                    path: self.target_path.clone(),
                });
            }
        }

        self.force_overwrite(doc, assets)
    }

    pub fn force_overwrite(
        &mut self,
        doc: &MapDocument,
        assets: &BTreeMap<String, Vec<u8>>,
    ) -> Result<PackageMetadata, StorageError> {
        let options = SaveOptions {
            backup_path: Some(self.backup_path()),
        };
        let metadata = save_package_with_assets(doc, assets, &self.target_path, &options)?;
        self.last_known_sha256 = Some(file_sha256(&self.target_path)?);
        Ok(metadata)
    }

    pub fn save_as_copy(
        &self,
        doc: &MapDocument,
        assets: &BTreeMap<String, Vec<u8>>,
        copy_path: &Path,
    ) -> Result<PackageMetadata, StorageError> {
        let metadata = save_package_with_assets(doc, assets, copy_path, &SaveOptions::default())?;
        Ok(metadata)
    }
}

fn recovery_file_path(recovery_root: &Path, doc_id: &str) -> PathBuf {
    recovery_root.join(doc_id).join("recovery.json")
}

pub fn write_recovery_snapshot(
    recovery_root: &Path,
    doc_id: &str,
    original_path: Option<&Path>,
    doc: &MapDocument,
) -> Result<RecoveryEntry, StorageError> {
    let title = doc
        .nodes
        .iter()
        .find(|node| node.id == doc.root_node_id)
        .map(|node| node.text.clone())
        .unwrap_or_else(|| "Untitled essay".to_string());

    let entry = RecoveryEntry {
        doc_id: doc_id.to_string(),
        title,
        saved_at: current_utc_rfc3339(),
        original_path: original_path.map(Path::to_path_buf),
        document: doc.clone(),
    };

    let target = recovery_file_path(recovery_root, doc_id);
    if let Some(parent) = target.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }

    let tmp_path = target.with_extension("json.tmp");
    let payload = serde_json::to_vec_pretty(&entry)?;
    {
        let mut tmp_file = File::create(&tmp_path)?;
        tmp_file.write_all(&payload)?;
        tmp_file.sync_all()?;
    }
    fs::rename(&tmp_path, &target)?;

    Ok(entry)
}

pub fn list_pending_recoveries(recovery_root: &Path) -> Result<Vec<RecoveryEntry>, StorageError> {
    if !recovery_root.exists() {
        return Ok(Vec::new());
    }

    let mut entries = Vec::new();
    for dir_entry in fs::read_dir(recovery_root)? {
        let dir_entry = dir_entry?;
        let candidate = dir_entry.path().join("recovery.json");
        if candidate.is_file()
            && let Ok(raw) = fs::read_to_string(&candidate)
            && let Ok(parsed) = serde_json::from_str::<RecoveryEntry>(&raw)
        {
            entries.push(parsed);
        }
    }

    entries.sort_by(|a, b| a.doc_id.cmp(&b.doc_id));
    Ok(entries)
}

pub fn accept_recovery(recovery_root: &Path, doc_id: &str) -> Result<RecoveryEntry, StorageError> {
    let target = recovery_file_path(recovery_root, doc_id);
    if !target.is_file() {
        return Err(StorageError::RecoveryNotFound(doc_id.to_string()));
    }
    let raw = fs::read_to_string(&target)?;
    let entry: RecoveryEntry = serde_json::from_str(&raw)?;
    let _ = fs::remove_file(&target);
    Ok(entry)
}

pub fn discard_recovery(recovery_root: &Path, doc_id: &str) -> Result<(), StorageError> {
    let target = recovery_file_path(recovery_root, doc_id);
    if !target.is_file() {
        return Err(StorageError::RecoveryNotFound(doc_id.to_string()));
    }
    fs::remove_file(&target)?;
    Ok(())
}
