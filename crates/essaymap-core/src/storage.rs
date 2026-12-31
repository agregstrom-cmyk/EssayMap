//! Live atomic autosave, previous-save backups, external-modification conflict checks, and crash recovery (M6 TDD stub).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::MapDocument;
use crate::package::{PackageError, PackageMetadata};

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
        _doc: &MapDocument,
        _assets: &BTreeMap<String, Vec<u8>>,
    ) -> Result<PackageMetadata, StorageError> {
        todo!("M6 TDD: implement AutosaveSession::save after Red-phase verification")
    }

    pub fn force_overwrite(
        &mut self,
        _doc: &MapDocument,
        _assets: &BTreeMap<String, Vec<u8>>,
    ) -> Result<PackageMetadata, StorageError> {
        todo!("M6 TDD: implement AutosaveSession::force_overwrite after Red-phase verification")
    }

    pub fn save_as_copy(
        &self,
        _doc: &MapDocument,
        _assets: &BTreeMap<String, Vec<u8>>,
        _copy_path: &Path,
    ) -> Result<PackageMetadata, StorageError> {
        todo!("M6 TDD: implement AutosaveSession::save_as_copy after Red-phase verification")
    }
}

pub fn write_recovery_snapshot(
    _recovery_root: &Path,
    _doc_id: &str,
    _original_path: Option<&Path>,
    _doc: &MapDocument,
) -> Result<RecoveryEntry, StorageError> {
    todo!("M6 TDD: implement write_recovery_snapshot after Red-phase verification")
}

pub fn list_pending_recoveries(_recovery_root: &Path) -> Result<Vec<RecoveryEntry>, StorageError> {
    todo!("M6 TDD: implement list_pending_recoveries after Red-phase verification")
}

pub fn accept_recovery(
    _recovery_root: &Path,
    _doc_id: &str,
) -> Result<RecoveryEntry, StorageError> {
    todo!("M6 TDD: implement accept_recovery after Red-phase verification")
}

pub fn discard_recovery(_recovery_root: &Path, _doc_id: &str) -> Result<(), StorageError> {
    todo!("M6 TDD: implement discard_recovery after Red-phase verification")
}
