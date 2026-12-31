//! Word 2021+ / Microsoft 365 OOXML DOCX exporter (M1 TDD stub).

use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::MapDocument;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Level4Mode {
    #[default]
    MultilevelList,
    Headings,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocxExportOptions {
    pub level4_mode: Level4Mode,
    pub apply_map_font: bool,
}

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("XML generation error: {0}")]
    Xml(String),
    #[error("invalid document for export: {0}")]
    InvalidDocument(String),
}

pub fn export_docx_bytes(
    _doc: &MapDocument,
    _options: &DocxExportOptions,
) -> Result<Vec<u8>, ExportError> {
    todo!("M1 TDD: implement export_docx_bytes after Red-phase verification")
}

pub fn export_docx_to_file(
    _doc: &MapDocument,
    _path: &Path,
    _options: &DocxExportOptions,
) -> Result<(), ExportError> {
    todo!("M1 TDD: implement export_docx_to_file after Red-phase verification")
}
