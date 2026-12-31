//! Canonical JSON Schema v1 validation (M0 TDD stub).

use serde_json::Value;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SchemaValidationError {
    #[error("invalid JSON input: {0}")]
    InvalidJson(#[from] serde_json::Error),
    #[error("schema compilation error: {0}")]
    SchemaCompile(String),
    #[error("document failed schema validation: {errors:?}")]
    ValidationFailed { errors: Vec<String> },
}

/// Returns the published canonical v1 JSON Schema as a `serde_json::Value`.
pub fn map_v1_schema() -> Result<Value, SchemaValidationError> {
    todo!("M0 TDD: load schemas/map.v1.schema.json after failing tests")
}

/// Validates an arbitrary JSON `Value` against `schemas/map.v1.schema.json`.
pub fn validate_map_json_value(_value: &Value) -> Result<(), SchemaValidationError> {
    todo!("M0 TDD: validate against map.v1.schema.json after failing tests")
}

/// Parses and validates a raw JSON string against `schemas/map.v1.schema.json`.
pub fn validate_map_json_str(_json: &str) -> Result<(), SchemaValidationError> {
    todo!("M0 TDD: validate JSON string against map.v1.schema.json after failing tests")
}
