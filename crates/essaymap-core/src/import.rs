//! Importers for canonical map.json, OPML 2.0, Markdown, and indented plain text (M7 TDD stub).

use thiserror::Error;

use crate::invariants::InvariantViolation;
use crate::model::MapDocument;
use crate::schema::SchemaValidationError;

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("schema validation failed: {0}")]
    Schema(#[from] SchemaValidationError),
    #[error("document failed structural invariants: {0:?}")]
    Invariants(Vec<InvariantViolation>),
    #[error("invalid XML/OPML input: {0}")]
    Xml(String),
    #[error("import source contains no nodes")]
    EmptyInput,
}

pub fn import_map_json(_raw_json: &str) -> Result<MapDocument, ImportError> {
    todo!("M7 TDD: implement import_map_json after Red-phase verification")
}

pub fn import_opml(_raw_opml: &str, _filename: &str) -> Result<MapDocument, ImportError> {
    todo!("M7 TDD: implement import_opml after Red-phase verification")
}

pub fn import_markdown(_raw_markdown: &str, _filename: &str) -> Result<MapDocument, ImportError> {
    todo!("M7 TDD: implement import_markdown after Red-phase verification")
}

pub fn import_indented_text(_raw_text: &str, _filename: &str) -> Result<MapDocument, ImportError> {
    todo!("M7 TDD: implement import_indented_text after Red-phase verification")
}
