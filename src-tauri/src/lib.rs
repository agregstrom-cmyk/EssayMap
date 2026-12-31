//! Tauri v2 desktop IPC bridge wiring frontend actions to `essaymap-core`.

use std::path::PathBuf;

use essaymap_core::export::docx::{DocxExportOptions, Level4Mode, export_docx_to_file};
use essaymap_core::model::MapDocument;
use essaymap_core::package::{
    LoadedPackage, PackageMetadata, SaveOptions, load_package, save_package,
};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportDocxResponse {
    pub success: bool,
    pub output_path: Option<String>,
    pub message: String,
}

fn default_library_dir() -> PathBuf {
    dirs::document_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("EssayMap")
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
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            new_map,
            open_map,
            save_map,
            export_docx_default
        ])
        .run(tauri::generate_context!())
        .expect("error while running EssayMap");
}
