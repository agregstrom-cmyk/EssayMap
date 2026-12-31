//! PNG visual mind map exporter with 1x/2x/3x scaling and optional transparency (M7 TDD stub).

use serde::{Deserialize, Serialize};

use crate::export::ExportReport;
use crate::export::docx::ExportError;
use crate::model::MapDocument;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PngExportOptions {
    pub scale: u8,
    pub transparent_background: bool,
}

impl Default for PngExportOptions {
    fn default() -> Self {
        Self {
            scale: 1,
            transparent_background: false,
        }
    }
}

pub fn export_png_bytes(
    _doc: &MapDocument,
    _options: &PngExportOptions,
) -> Result<(Vec<u8>, ExportReport), ExportError> {
    todo!("M7 TDD: implement export_png_bytes after Red-phase verification")
}
