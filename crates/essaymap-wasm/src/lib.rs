//! WebAssembly (`wasm-bindgen`) bindings and pure-Rust JSON/byte façade for `essaymap-core`.

use std::collections::BTreeMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use essaymap_core::export::docx::{FullDocxExportOptions, export_docx_to_bytes};
use essaymap_core::export::markdown::{MarkdownExportOptions, export_markdown};
use essaymap_core::export::opml::{OpmlExportOptions, export_opml};
use essaymap_core::export::png::{PngExportOptions, export_png_bytes};
use essaymap_core::import::{import_indented_text, import_map_json, import_markdown, import_opml};
use essaymap_core::invariants::validate_invariants;
use essaymap_core::model::MapDocument;
use essaymap_core::package::{PackageLimits, load_package_from_bytes, save_package_to_bytes};
use essaymap_core::schema::validate_map_json_str;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedPackagePayload {
    pub document_json: String,
    pub metadata_json: String,
    pub assets_base64: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BinaryExportPayload {
    pub bytes_base64: String,
    pub warnings: Vec<String>,
    pub summary: String,
    pub exported_nodes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextExportPayload {
    pub content: String,
    pub warnings: Vec<String>,
    pub summary: String,
    pub exported_nodes: usize,
}

fn decode_assets_map(assets_json: &str) -> Result<BTreeMap<String, Vec<u8>>, String> {
    if assets_json.trim().is_empty() || assets_json.trim() == "{}" {
        return Ok(BTreeMap::new());
    }
    let raw: BTreeMap<String, String> =
        serde_json::from_str(assets_json).map_err(|e| format!("Invalid assets JSON: {e}"))?;
    let mut out = BTreeMap::new();
    for (path, b64) in raw {
        let stripped = b64
            .split_once(",")
            .map(|(_, data)| data)
            .unwrap_or(b64.as_str());
        let bytes = BASE64
            .decode(stripped.trim())
            .map_err(|e| format!("Invalid base64 for asset '{path}': {e}"))?;
        out.insert(path, bytes);
    }
    Ok(out)
}

fn parse_document(document_json: &str) -> Result<MapDocument, String> {
    validate_map_json_str(document_json).map_err(|e| format!("Schema validation failed: {e}"))?;
    let doc = MapDocument::from_json_str(document_json)
        .map_err(|e| format!("Document JSON parse failed: {e}"))?;
    validate_invariants(&doc).map_err(|e| format!("Document invariant violation: {e:?}"))?;
    Ok(doc)
}

/// Pure-Rust façade functions (tested natively via `cargo test -p essaymap-wasm`).
pub mod facade {
    use super::*;

    pub fn validate_document(document_json: &str) -> Result<(), String> {
        let _ = parse_document(document_json)?;
        Ok(())
    }

    pub fn package_to_essaymap_bytes(
        document_json: &str,
        assets_json: &str,
    ) -> Result<Vec<u8>, String> {
        let doc = parse_document(document_json)?;
        let assets = decode_assets_map(assets_json)?;
        let (bytes, _) =
            save_package_to_bytes(&doc, &assets).map_err(|e| format!("Package save error: {e}"))?;
        Ok(bytes)
    }

    pub fn load_essaymap_bytes(bytes: &[u8]) -> Result<LoadedPackagePayload, String> {
        let loaded = load_package_from_bytes(bytes, &PackageLimits::default())
            .map_err(|e| format!("Package load error: {e}"))?;
        let document_json = loaded
            .document
            .to_json_string_pretty()
            .map_err(|e| format!("Serialize document failed: {e}"))?;
        let metadata_json = serde_json::to_string(&loaded.metadata)
            .map_err(|e| format!("Serialize metadata failed: {e}"))?;
        let assets_base64 = loaded
            .assets
            .into_iter()
            .map(|(k, v)| (k, BASE64.encode(v)))
            .collect();
        Ok(LoadedPackagePayload {
            document_json,
            metadata_json,
            assets_base64,
        })
    }

    pub fn export_docx_payload(
        document_json: &str,
        options_json: &str,
        assets_json: &str,
    ) -> Result<BinaryExportPayload, String> {
        let doc = parse_document(document_json)?;
        let options: FullDocxExportOptions = if options_json.trim().is_empty() {
            FullDocxExportOptions::default()
        } else {
            serde_json::from_str(options_json)
                .map_err(|e| format!("Invalid DOCX options JSON: {e}"))?
        };
        let assets = decode_assets_map(assets_json)?;
        let (bytes, report) = export_docx_to_bytes(&doc, &assets, &options)
            .map_err(|e| format!("DOCX export error: {e}"))?;
        Ok(BinaryExportPayload {
            bytes_base64: BASE64.encode(bytes),
            warnings: report.warnings,
            summary: report.summary,
            exported_nodes: report.exported_nodes,
        })
    }

    pub fn export_structured_payload(
        format: &str,
        document_json: &str,
        options_json: &str,
    ) -> Result<TextExportPayload, String> {
        let doc = parse_document(document_json)?;
        match format {
            "markdown" => {
                let options: MarkdownExportOptions = if options_json.trim().is_empty() {
                    MarkdownExportOptions::default()
                } else {
                    serde_json::from_str(options_json)
                        .map_err(|e| format!("Invalid Markdown options JSON: {e}"))?
                };
                let (content, report) = export_markdown(&doc, &options)
                    .map_err(|e| format!("Markdown export error: {e}"))?;
                Ok(TextExportPayload {
                    content,
                    warnings: report.warnings,
                    summary: report.summary,
                    exported_nodes: report.exported_nodes,
                })
            }
            "opml" => {
                let options: OpmlExportOptions = if options_json.trim().is_empty() {
                    OpmlExportOptions::default()
                } else {
                    serde_json::from_str(options_json)
                        .map_err(|e| format!("Invalid OPML options JSON: {e}"))?
                };
                let (content, report) =
                    export_opml(&doc, &options).map_err(|e| format!("OPML export error: {e}"))?;
                Ok(TextExportPayload {
                    content,
                    warnings: report.warnings,
                    summary: report.summary,
                    exported_nodes: report.exported_nodes,
                })
            }
            other => Err(format!("Unsupported structured export format: {other}")),
        }
    }

    pub fn export_png_payload(
        document_json: &str,
        options_json: &str,
    ) -> Result<BinaryExportPayload, String> {
        let doc = parse_document(document_json)?;
        let options: PngExportOptions = if options_json.trim().is_empty() {
            PngExportOptions::default()
        } else {
            serde_json::from_str(options_json)
                .map_err(|e| format!("Invalid PNG options JSON: {e}"))?
        };
        let (bytes, report) =
            export_png_bytes(&doc, &options).map_err(|e| format!("PNG export error: {e}"))?;
        Ok(BinaryExportPayload {
            bytes_base64: BASE64.encode(bytes),
            warnings: report.warnings,
            summary: report.summary,
            exported_nodes: report.exported_nodes,
        })
    }

    pub fn import_document(format: &str, filename: &str, content: &str) -> Result<String, String> {
        let doc = match format {
            "json" | "map.json" => import_map_json(content),
            "opml" => import_opml(content, filename),
            "markdown" | "md" => import_markdown(content, filename),
            "text" | "txt" => import_indented_text(content, filename),
            other => return Err(format!("Unsupported import format: {other}")),
        }
        .map_err(|e| format!("Import error: {e}"))?;

        doc.to_json_string_pretty()
            .map_err(|e| format!("Serialize imported document failed: {e}"))
    }
}

#[wasm_bindgen]
pub fn validate_document(document_json: &str) -> Result<bool, JsValue> {
    facade::validate_document(document_json)
        .map(|()| true)
        .map_err(|e| JsValue::from_str(&e))
}

#[wasm_bindgen]
pub fn package_to_essaymap_bytes(
    document_json: &str,
    assets_json: &str,
) -> Result<Vec<u8>, JsValue> {
    facade::package_to_essaymap_bytes(document_json, assets_json).map_err(|e| JsValue::from_str(&e))
}

#[wasm_bindgen]
pub fn load_essaymap_bytes(bytes: &[u8]) -> Result<String, JsValue> {
    let payload = facade::load_essaymap_bytes(bytes).map_err(|e| JsValue::from_str(&e))?;
    serde_json::to_string(&payload).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn export_docx_json(
    document_json: &str,
    options_json: &str,
    assets_json: &str,
) -> Result<String, JsValue> {
    let payload = facade::export_docx_payload(document_json, options_json, assets_json)
        .map_err(|e| JsValue::from_str(&e))?;
    serde_json::to_string(&payload).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn export_structured_json(
    format: &str,
    document_json: &str,
    options_json: &str,
) -> Result<String, JsValue> {
    let payload = facade::export_structured_payload(format, document_json, options_json)
        .map_err(|e| JsValue::from_str(&e))?;
    serde_json::to_string(&payload).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn export_png_json(document_json: &str, options_json: &str) -> Result<String, JsValue> {
    let payload = facade::export_png_payload(document_json, options_json)
        .map_err(|e| JsValue::from_str(&e))?;
    serde_json::to_string(&payload).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn import_document(format: &str, filename: &str, content: &str) -> Result<String, JsValue> {
    facade::import_document(format, filename, content).map_err(|e| JsValue::from_str(&e))
}
