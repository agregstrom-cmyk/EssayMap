//! `.essaymap` ZIP package storage, atomic saves, backup retention, and security limits.

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{Cursor, Read, Seek, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::model::MapDocument;
use crate::schema::{SchemaValidationError, validate_map_json_str, validate_map_json_value};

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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedPackage {
    pub document: MapDocument,
    pub metadata: PackageMetadata,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoadedPackageWithAssets {
    pub document: MapDocument,
    pub metadata: PackageMetadata,
    pub assets: BTreeMap<String, Vec<u8>>,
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

fn validate_archive_entry_path(name: &str) -> Result<(), PackageError> {
    if name.is_empty()
        || name.contains('\\')
        || name.contains('\0')
        || name.contains(':')
        || name.starts_with('/')
    {
        return Err(PackageError::UnsafeArchivePath(name.to_string()));
    }

    for segment in name.split('/') {
        if segment == ".." || segment == "." {
            return Err(PackageError::UnsafeArchivePath(name.to_string()));
        }
    }

    let is_allowed = name == "map.json"
        || name == "metadata.json"
        || name == "assets/"
        || name
            .strip_prefix("assets/")
            .is_some_and(|rest| !rest.is_empty() && !rest.contains('/'));

    if !is_allowed {
        return Err(PackageError::UnsafeArchivePath(name.to_string()));
    }

    Ok(())
}

fn current_utc_rfc3339() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string())
}

fn build_metadata(doc: &MapDocument) -> PackageMetadata {
    let doc_id = doc
        .extra
        .get("docId")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    let title = doc
        .nodes
        .iter()
        .find(|n| n.id == doc.root_node_id)
        .map(|n| n.text.clone())
        .unwrap_or_else(|| "Untitled essay".to_string());

    PackageMetadata {
        doc_id,
        title,
        node_count: doc.nodes.len(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        saved_at: current_utc_rfc3339(),
    }
}

fn read_bounded<R: Read>(
    entry: &mut zip::read::ZipFile<'_, R>,
    entry_name: &str,
    limit: u64,
) -> Result<Vec<u8>, PackageError> {
    if entry.size() > limit {
        return Err(PackageError::ArchiveLimitExceeded {
            entry: entry_name.to_string(),
            limit,
        });
    }

    let mut buf = Vec::new();
    let mut limited = entry.take(limit.saturating_add(1));
    limited.read_to_end(&mut buf)?;

    if (buf.len() as u64) > limit {
        return Err(PackageError::ArchiveLimitExceeded {
            entry: entry_name.to_string(),
            limit,
        });
    }

    Ok(buf)
}

pub fn save_package_to_bytes(
    doc: &MapDocument,
    assets: &BTreeMap<String, Vec<u8>>,
) -> Result<(Vec<u8>, PackageMetadata), PackageError> {
    let map_json = doc
        .to_json_string_pretty()
        .map_err(SchemaValidationError::InvalidJson)?;
    validate_map_json_str(&map_json)?;

    let referenced_assets: HashSet<&str> = doc
        .nodes
        .iter()
        .filter_map(|node| node.attachments.as_deref())
        .flatten()
        .map(|att| att.asset_path.as_str())
        .collect();

    for asset_path in &referenced_assets {
        validate_archive_entry_path(asset_path)?;
        if let Some(bytes) = assets.get(*asset_path)
            && (bytes.len() as u64) > DEFAULT_MAX_ATTACHMENT_BYTES
        {
            return Err(PackageError::ArchiveLimitExceeded {
                entry: (*asset_path).to_string(),
                limit: DEFAULT_MAX_ATTACHMENT_BYTES,
            });
        }
    }

    let metadata = build_metadata(doc);
    let metadata_json =
        serde_json::to_string_pretty(&metadata).map_err(SchemaValidationError::InvalidJson)?;

    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut cursor);
        let zip_opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        writer.start_file("map.json", zip_opts)?;
        writer.write_all(map_json.as_bytes())?;

        writer.start_file("metadata.json", zip_opts)?;
        writer.write_all(metadata_json.as_bytes())?;

        for (asset_path, bytes) in assets {
            if !referenced_assets.contains(asset_path.as_str()) {
                continue;
            }
            validate_archive_entry_path(asset_path)?;
            writer.start_file(asset_path, zip_opts)?;
            writer.write_all(bytes)?;
        }

        writer.finish()?;
    }

    Ok((cursor.into_inner(), metadata))
}

pub fn save_package(
    doc: &MapDocument,
    path: &Path,
    options: &SaveOptions,
) -> Result<PackageMetadata, PackageError> {
    save_package_with_assets(doc, &BTreeMap::new(), path, options)
}

pub fn save_package_with_assets(
    doc: &MapDocument,
    assets: &BTreeMap<String, Vec<u8>>,
    path: &Path,
    options: &SaveOptions,
) -> Result<PackageMetadata, PackageError> {
    let (zip_bytes, metadata) = save_package_to_bytes(doc, assets)?;

    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }

    let tmp_path = path.with_extension("essaymap.tmp");

    let write_result: Result<(), PackageError> = (|| {
        let mut tmp_file = File::create(&tmp_path)?;
        tmp_file.write_all(&zip_bytes)?;
        tmp_file.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_result {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if path.exists()
        && let Some(backup_path) = &options.backup_path
    {
        if let Some(backup_parent) = backup_path.parent()
            && !backup_parent.as_os_str().is_empty()
        {
            fs::create_dir_all(backup_parent)?;
        }
        fs::copy(path, backup_path)?;
    }

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(PackageError::Io(err));
    }

    Ok(metadata)
}

pub fn load_package_from_bytes(
    bytes: &[u8],
    limits: &PackageLimits,
) -> Result<LoadedPackageWithAssets, PackageError> {
    load_package_from_reader(Cursor::new(bytes), limits)
}

pub fn load_package(path: &Path) -> Result<LoadedPackage, PackageError> {
    load_package_with_limits(path, &PackageLimits::default())
}

pub fn load_package_with_limits(
    path: &Path,
    limits: &PackageLimits,
) -> Result<LoadedPackage, PackageError> {
    let loaded = load_package_with_assets(path, limits)?;
    Ok(LoadedPackage {
        document: loaded.document,
        metadata: loaded.metadata,
    })
}

pub fn load_package_with_assets(
    path: &Path,
    limits: &PackageLimits,
) -> Result<LoadedPackageWithAssets, PackageError> {
    let file = File::open(path)?;
    load_package_from_reader(file, limits)
}

fn load_package_from_reader<R: Read + Seek>(
    reader: R,
    limits: &PackageLimits,
) -> Result<LoadedPackageWithAssets, PackageError> {
    let mut archive = ZipArchive::new(reader)?;

    if archive.len() > limits.max_entries {
        return Err(PackageError::ArchiveLimitExceeded {
            entry: "<archive-entry-count>".to_string(),
            limit: limits.max_entries as u64,
        });
    }

    let mut total_uncompressed: u64 = 0;
    let mut map_bytes: Option<Vec<u8>> = None;
    let mut metadata_bytes: Option<Vec<u8>> = None;
    let mut assets: BTreeMap<String, Vec<u8>> = BTreeMap::new();

    for idx in 0..archive.len() {
        let mut entry = archive.by_index(idx)?;
        let entry_name = entry.name().to_string();
        validate_archive_entry_path(&entry_name)?;

        if entry.is_dir() {
            continue;
        }

        let entry_limit = if entry_name == "map.json" || entry_name == "metadata.json" {
            limits.max_json_bytes
        } else {
            limits.max_attachment_bytes
        };

        let bytes = read_bounded(&mut entry, &entry_name, entry_limit)?;
        total_uncompressed = total_uncompressed.saturating_add(bytes.len() as u64);
        if total_uncompressed > limits.max_total_uncompressed_bytes {
            return Err(PackageError::ArchiveLimitExceeded {
                entry: entry_name,
                limit: limits.max_total_uncompressed_bytes,
            });
        }

        if entry_name == "map.json" {
            map_bytes = Some(bytes);
        } else if entry_name == "metadata.json" {
            metadata_bytes = Some(bytes);
        } else if entry_name.starts_with("assets/") {
            assets.insert(entry_name, bytes);
        }
    }

    let raw_map = map_bytes.ok_or_else(|| PackageError::MissingEntry("map.json".to_string()))?;
    let map_value: Value =
        serde_json::from_slice(&raw_map).map_err(SchemaValidationError::InvalidJson)?;

    if let Some(version_u64) = map_value.get("version").and_then(Value::as_u64)
        && version_u64 > u64::from(SUPPORTED_FORMAT_VERSION)
    {
        return Err(PackageError::UnsupportedVersion {
            found: version_u64 as u32,
            supported: SUPPORTED_FORMAT_VERSION,
        });
    }

    validate_map_json_value(&map_value)?;
    let document: MapDocument =
        serde_json::from_value(map_value).map_err(SchemaValidationError::InvalidJson)?;

    let metadata = match metadata_bytes {
        Some(raw_meta) => serde_json::from_slice::<PackageMetadata>(&raw_meta)
            .unwrap_or_else(|_| build_metadata(&document)),
        None => build_metadata(&document),
    };

    Ok(LoadedPackageWithAssets {
        document,
        metadata,
        assets,
    })
}
