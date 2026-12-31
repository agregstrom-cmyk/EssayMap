//! Markdown (.md) structured outline exporter (M7 TDD stub).

use serde::{Deserialize, Serialize};

use crate::export::ExportReport;
use crate::model::MapDocument;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MarkdownPreset {
    #[default]
    HeadingsAndBullets,
    BulletList,
    SelectedBranch {
        root_node_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkdownExportOptions {
    pub preset: MarkdownPreset,
    pub include_notes: bool,
    pub include_cross_links: bool,
    pub include_detached: bool,
    pub include_tags_and_icons: bool,
}

pub fn export_markdown(
    _doc: &MapDocument,
    _options: &MarkdownExportOptions,
) -> (String, ExportReport) {
    todo!("M7 TDD: implement export_markdown after Red-phase verification")
}
