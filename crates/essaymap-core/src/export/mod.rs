//! Document export engines (Word 2021+ DOCX, Markdown, OPML 2.0, and PNG).

use serde::{Deserialize, Serialize};

pub mod docx;
pub mod markdown;
pub mod opml;
pub mod png;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportReport {
    pub exported_nodes: usize,
    pub warnings: Vec<String>,
    pub summary: String,
}
