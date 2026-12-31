//! In-map Find & Replace and 100% offline full-text Library Search (M6 TDD stub).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::library::{LibraryConfig, LibraryError};
use crate::model::MapDocument;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchOptions {
    pub case_sensitive: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MatchField {
    Title,
    Note,
    Tag,
    Link,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchMatch {
    pub node_id: String,
    pub field: MatchField,
    pub matched_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySearchHit {
    pub doc_id: String,
    pub title: String,
    pub path: PathBuf,
    pub node_id: String,
    pub field: MatchField,
    pub snippet: String,
}

pub fn find_in_document(
    _doc: &MapDocument,
    _query: &str,
    _options: SearchOptions,
) -> Vec<SearchMatch> {
    todo!("M6 TDD: implement find_in_document after Red-phase verification")
}

pub fn replace_in_document(
    _doc: &mut MapDocument,
    _query: &str,
    _replacement: &str,
    _options: SearchOptions,
    _target_node_id: Option<&str>,
) -> usize {
    todo!("M6 TDD: implement replace_in_document after Red-phase verification")
}

pub fn search_library(
    _config: &LibraryConfig,
    _query: &str,
    _options: SearchOptions,
) -> Result<Vec<LibrarySearchHit>, LibraryError> {
    todo!("M6 TDD: implement search_library after Red-phase verification")
}
