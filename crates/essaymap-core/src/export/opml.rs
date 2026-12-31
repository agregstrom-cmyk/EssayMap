//! OPML 2.0 structured outline exporter (M7 TDD stub).

use serde::{Deserialize, Serialize};

use crate::export::ExportReport;
use crate::export::docx::ExportError;
use crate::model::MapDocument;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpmlExportOptions {
    pub include_notes: bool,
    pub include_detached: bool,
}

pub fn export_opml(
    _doc: &MapDocument,
    _options: &OpmlExportOptions,
) -> Result<(String, ExportReport), ExportError> {
    todo!("M7 TDD: implement export_opml after Red-phase verification")
}
