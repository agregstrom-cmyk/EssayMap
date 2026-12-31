//! `.essaymap` ZIP package storage, atomic saves, backup retention, and security limits (M1 TDD stub).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::MapDocument;
use crate::schema::SchemaValidationError;

pub const SUPPORTED_FORMAT_VERSION: u32 = 1;
pub const DEFAULT_MAX_ATTACHMENT_BYTES: u64 = 25 * 1024 * 1024;
pub const DEFAULT_MAX_JSON_BYTES: u64 = 50 * 1024 * 1024;
pub const DEFAULT_MAX_TOTAL_UNCOMPRESSED_BYTES: u64 = 500 * 1024 * 1024;
pub const DEFAULT_MAX_ARCHIVE_ENTRIES: usize = 5_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageMetadata {
    pub doc_id: String,
    pub title: String,
    pub node_count: usize,
    pub app_version: String,
    pub saved_at: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoadedPackage {
    pub document: MapDocument,
    pub metadata: PackageMetadata,
}

#[derive(Debug, Clone, Default)]
pub struct SaveOptions {
    pub backup_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy)]
pub struct PackageLimits {
    pub max_json_bytes: u64,
    pub max_attachment_bytes: u64,
    pub max_total_uncompressed_bytes: u64,
    pub max_entries: usize,
}

impl Default for PackageLimits {
    fn default() -> Self {
        Self {
            max_json_bytes: DEFAULT_MAX_JSON_BYTES,
            max_attachment_bytes: DEFAULT_MAX_ATTACHMENT_BYTES,
            max_total_uncompressed_bytes: DEFAULT_MAX_TOTAL_UNCOMPRESSED_BYTES,
            max_entries: DEFAULT_MAX_ARCHIVE_ENTRIES,
        }
    }
}

#[derive(Debug, Error)]
pub enum PackageError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("ZIP archive error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("schema validation error: {0}")]
    Schema(#[from] SchemaValidationError),
    #[error("unsupported EssayMap format version {found} (supported: {supported})")]
    UnsupportedVersion { found: u32, supported: u32 },
    #[error("missing required archive entry: {0}")]
    MissingEntry(String),
    #[error("unsafe archive entry path rejected: {0}")]
    UnsafeArchivePath(String),
    #[error("archive entry '{entry}' exceeded safe size limit of {limit} bytes")]
    ArchiveLimitExceeded { entry: String, limit: u64 },
}

pub fn save_package(
    _doc: &MapDocument,
    _path: &Path,
    _options: &SaveOptions,
) -> Result<PackageMetadata, PackageError> {
    todo!("M1 TDD: implement save_package after Red-phase verification")
}

pub fn load_package(_path: &Path) -> Result<LoadedPackage, PackageError> {
    todo!("M1 TDD: implement load_package after Red-phase verification")
}

pub fn load_package_with_limits(
    _path: &Path,
    _limits: &PackageLimits,
) -> Result<LoadedPackage, PackageError> {
    todo!("M1 TDD: implement load_package_with_limits after Red-phase verification")
}
