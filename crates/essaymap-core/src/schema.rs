//! Canonical JSON Schema v1 loading and offline validation.

use std::sync::OnceLock;

use jsonschema::Validator;
use serde_json::Value;
use thiserror::Error;

const MAP_V1_SCHEMA_STR: &str = include_str!("../../../schemas/map.v1.schema.json");

static COMPILED_SCHEMA: OnceLock<Result<Validator, String>> = OnceLock::new();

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
    serde_json::from_str(MAP_V1_SCHEMA_STR).map_err(SchemaValidationError::InvalidJson)
}

fn compiled_validator() -> Result<&'static Validator, SchemaValidationError> {
    let cached = COMPILED_SCHEMA.get_or_init(|| {
        let schema_val: Value =
            serde_json::from_str(MAP_V1_SCHEMA_STR).map_err(|err| err.to_string())?;
        jsonschema::draft202012::new(&schema_val).map_err(|err| err.to_string())
    });

    match cached {
        Ok(validator) => Ok(validator),
        Err(message) => Err(SchemaValidationError::SchemaCompile(message.clone())),
    }
}

/// Validates an arbitrary JSON `Value` against `schemas/map.v1.schema.json`.
pub fn validate_map_json_value(value: &Value) -> Result<(), SchemaValidationError> {
    let validator = compiled_validator()?;
    let errors: Vec<String> = validator
        .iter_errors(value)
        .map(|err| format!("{}: {}", err.instance_path, err))
        .collect();

    if errors.is_empty() {
        Ok(())
    } else {
        Err(SchemaValidationError::ValidationFailed { errors })
    }
}

/// Parses and validates a raw JSON string against `schemas/map.v1.schema.json`.
pub fn validate_map_json_str(json: &str) -> Result<(), SchemaValidationError> {
    let value: Value = serde_json::from_str(json)?;
    validate_map_json_value(&value)
}
