//! Tauri v2 desktop IPC bridge wiring frontend actions to `essaymap-core`.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use essaymap_core::export::docx::{
    DocxExportOptions, DocxPreset, FullDocxExportOptions, Level4Mode, export_docx_to_file,
    export_docx_with_assets,
};
use essaymap_core::export::markdown::{MarkdownExportOptions, export_markdown};
use essaymap_core::export::opml::{OpmlExportOptions, export_opml};
use essaymap_core::export::png::{PngExportOptions, export_png_bytes};
use essaymap_core::library::{
    LibraryConfig, LibraryMapEntry, default_library_folder, scan_library,
};
use essaymap_core::model::MapDocument;
use essaymap_core::package::{
    LoadedPackage, PackageMetadata, SaveOptions, load_package, save_package,
};
use essaymap_core::search::{LibrarySearchHit, SearchOptions, search_library};
use essaymap_core::versioning::{
    DEFAULT_MAX_VERSIONS, VersionEntry, VersionStore, VersionTrigger, default_versions_dir,
};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportDocxResponse {
    pub success: bool,
    pub output_path: Option<String>,
    pub message: String,
    pub warnings: Vec<String>,
}

fn default_library_dir() -> PathBuf {
    default_library_folder(&dirs::document_dir().unwrap_or_else(|| PathBuf::from(".")))
}

fn default_version_store() -> VersionStore {
    let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    VersionStore::new(default_versions_dir(&base), DEFAULT_MAX_VERSIONS)
}

fn sanitise_filename(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == ' ' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "Untitled_essay".to_string()
    } else {
        trimmed.to_string()
    }
}

#[tauri::command]
fn new_map(title: String) -> MapDocument {
    MapDocument::new_essay(title)
}

#[tauri::command]
fn open_map(path: String) -> Result<LoadedPackage, String> {
    load_package(&PathBuf::from(path)).map_err(|err| err.to_string())
}

#[tauri::command]
fn save_map(
    doc: MapDocument,
    path: String,
    backup_path: Option<String>,
) -> Result<PackageMetadata, String> {
    let options = SaveOptions {
        backup_path: backup_path.map(PathBuf::from),
    };
    save_package(&doc, &PathBuf::from(path), &options).map_err(|err| err.to_string())
}

#[tauri::command]
fn export_docx_default(
    title: String,
    document_json: String,
    apply_map_font: bool,
    level4_mode: Level4Mode,
) -> Result<ExportDocxResponse, String> {
    let doc = MapDocument::from_json_str(&document_json).map_err(|err| err.to_string())?;
    let filename = format!("{}.docx", sanitise_filename(&title));
    let output_path = default_library_dir().join(&filename);
    let options = DocxExportOptions {
        level4_mode,
        apply_map_font,
    };

    export_docx_to_file(&doc, &output_path, &options).map_err(|err| err.to_string())?;

    Ok(ExportDocxResponse {
        success: true,
        output_path: Some(output_path.display().to_string()),
        message: format!("Exported {filename} successfully."),
        warnings: Vec::new(),
    })
}

#[tauri::command]
fn export_docx_full(
    title: String,
    document_json: String,
    options: FullDocxExportOptions,
) -> Result<ExportDocxResponse, String> {
    let doc = MapDocument::from_json_str(&document_json).map_err(|err| err.to_string())?;
    let filename = format!("{}.docx", sanitise_filename(&title));
    let output_path = default_library_dir().join(&filename);
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }

    let (bytes, report) =
        export_docx_with_assets(&doc, &BTreeMap::new(), &options).map_err(|err| err.to_string())?;
    fs::write(&output_path, bytes).map_err(|err| err.to_string())?;

    Ok(ExportDocxResponse {
        success: true,
        output_path: Some(output_path.display().to_string()),
        message: report.summary,
        warnings: report.warnings,
    })
}

#[tauri::command]
fn export_structured_file(
    format: String,
    title: String,
    document_json: String,
    include_notes: bool,
    include_detached: bool,
    include_cross_links: bool,
    include_tags_and_icons: bool,
) -> Result<ExportDocxResponse, String> {
    let doc = MapDocument::from_json_str(&document_json).map_err(|err| err.to_string())?;
    let (content, ext, report) = if format == "opml" {
        let (xml, report) = export_opml(
            &doc,
            &OpmlExportOptions {
                include_notes,
                include_detached,
            },
        )
        .map_err(|err| err.to_string())?;
        (xml, "opml", report)
    } else {
        let (md, report) = export_markdown(
            &doc,
            &MarkdownExportOptions {
                include_notes,
                include_detached,
                include_cross_links,
                include_tags_and_icons,
                ..Default::default()
            },
        );
        (md, "md", report)
    };

    let filename = format!("{}.{ext}", sanitise_filename(&title));
    let output_path = default_library_dir().join(&filename);
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    fs::write(&output_path, content).map_err(|err| err.to_string())?;

    Ok(ExportDocxResponse {
        success: true,
        output_path: Some(output_path.display().to_string()),
        message: report.summary,
        warnings: report.warnings,
    })
}

#[tauri::command]
fn export_png_file(
    title: String,
    document_json: String,
    scale: u8,
    transparent_background: bool,
) -> Result<ExportDocxResponse, String> {
    let doc = MapDocument::from_json_str(&document_json).map_err(|err| err.to_string())?;
    let (bytes, report) = export_png_bytes(
        &doc,
        &PngExportOptions {
            scale,
            transparent_background,
        },
    )
    .map_err(|err| err.to_string())?;

    let filename = format!("{}.png", sanitise_filename(&title));
    let output_path = default_library_dir().join(&filename);
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    fs::write(&output_path, bytes).map_err(|err| err.to_string())?;

    Ok(ExportDocxResponse {
        success: true,
        output_path: Some(output_path.display().to_string()),
        message: report.summary,
        warnings: report.warnings,
    })
}

#[tauri::command]
fn list_versions(doc_id: String) -> Result<Vec<VersionEntry>, String> {
    default_version_store()
        .list_versions(&doc_id)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn create_version(
    doc_id: String,
    document_json: String,
    trigger: VersionTrigger,
    label: Option<String>,
) -> Result<Option<VersionEntry>, String> {
    let doc = MapDocument::from_json_str(&document_json).map_err(|err| err.to_string())?;
    default_version_store()
        .record_version(&doc_id, &doc, &BTreeMap::new(), trigger, label)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn restore_version(doc_id: String, version_id: String) -> Result<String, String> {
    let restored = default_version_store()
        .restore_version(&doc_id, &version_id, None)
        .map_err(|err| err.to_string())?;
    restored
        .document
        .to_json_string_pretty()
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn list_library(custom_folders: Vec<String>) -> Result<Vec<LibraryMapEntry>, String> {
    let mut cfg = LibraryConfig::with_default_folder(default_library_dir());
    for folder in custom_folders {
        cfg.add_custom_folder(PathBuf::from(folder));
    }
    scan_library(&cfg).map_err(|err| err.to_string())
}

#[tauri::command]
fn search_library_maps(
    custom_folders: Vec<String>,
    query: String,
) -> Result<Vec<LibrarySearchHit>, String> {
    let mut cfg = LibraryConfig::with_default_folder(default_library_dir());
    for folder in custom_folders {
        cfg.add_custom_folder(PathBuf::from(folder));
    }
    search_library(&cfg, &query, SearchOptions::default()).map_err(|err| err.to_string())
}

#[allow(dead_code)]
fn _default_docx_preset() -> DocxPreset {
    DocxPreset::EssayOutline
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            new_map,
            open_map,
            save_map,
            export_docx_default,
            export_docx_full,
            export_structured_file,
            export_png_file,
            list_versions,
            create_version,
            restore_version,
            list_library,
            search_library_maps
        ])
        .run(tauri::generate_context!())
        .expect("error while running EssayMap");
}
