//! Portable rich-text spans, hyperlink validation, node styling, curated 16-icon set, tags, and attachment helpers (M5 TDD stub).

use crate::model::{Attachment, AttachmentKind, MapDocument, NodeStyle, RichTextSpan};
use thiserror::Error;

pub const MIN_FONT_SIZE: f64 = 8.0;
pub const MAX_FONT_SIZE: f64 = 72.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CuratedIcon {
    pub id: &'static str,
    pub label: &'static str,
}

/// Curated built-in node icon set (populated in M5 Green phase).
pub const CURATED_ICONS: &[CuratedIcon] = &[];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentInput {
    pub filename: String,
    pub mime_type: String,
    pub kind: AttachmentKind,
    pub bytes: Vec<u8>,
    pub alt_text: Option<String>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RichContentError {
    #[error("node not found: {0}")]
    NodeNotFound(String),
    #[error("unsafe or unsupported URL scheme: {0}")]
    UnsafeUrl(String),
    #[error("font size {0} is outside the valid range (8–72)")]
    InvalidFontSize(String),
    #[error("unknown curated node icon: {0}")]
    UnknownIcon(String),
    #[error(
        "attachment '{filename}' ({size_bytes} bytes) exceeds the 25 MB limit ({limit_bytes} bytes)"
    )]
    AttachmentTooLarge {
        filename: String,
        size_bytes: u64,
        limit_bytes: u64,
    },
    #[error("invalid attachment filename: {0}")]
    InvalidFilename(String),
    #[error("attachment not found: {0}")]
    AttachmentNotFound(String),
}

pub fn validate_url(_url: &str) -> Result<(), RichContentError> {
    todo!("M5 TDD: implement validate_url after Red-phase verification")
}

pub fn spans_to_plain_text(_spans: &[RichTextSpan]) -> String {
    todo!("M5 TDD: implement spans_to_plain_text after Red-phase verification")
}

pub fn compute_sha256_hex(_bytes: &[u8]) -> String {
    todo!("M5 TDD: implement compute_sha256_hex after Red-phase verification")
}

pub fn set_node_rich_text(
    _doc: &mut MapDocument,
    _node_id: &str,
    _spans: Vec<RichTextSpan>,
) -> Result<(), RichContentError> {
    todo!("M5 TDD: implement set_node_rich_text after Red-phase verification")
}

pub fn set_node_note_rich_text(
    _doc: &mut MapDocument,
    _node_id: &str,
    _spans: Vec<RichTextSpan>,
) -> Result<(), RichContentError> {
    todo!("M5 TDD: implement set_node_note_rich_text after Red-phase verification")
}

pub fn add_node_link(
    _doc: &mut MapDocument,
    _node_id: &str,
    _url: impl Into<String>,
    _label: Option<String>,
) -> Result<(), RichContentError> {
    todo!("M5 TDD: implement add_node_link after Red-phase verification")
}

pub fn set_node_style(
    _doc: &mut MapDocument,
    _node_id: &str,
    _style: NodeStyle,
) -> Result<(), RichContentError> {
    todo!("M5 TDD: implement set_node_style after Red-phase verification")
}

pub fn set_node_icon(
    _doc: &mut MapDocument,
    _node_id: &str,
    _icon: Option<&str>,
) -> Result<(), RichContentError> {
    todo!("M5 TDD: implement set_node_icon after Red-phase verification")
}

pub fn add_node_tag(
    _doc: &mut MapDocument,
    _node_id: &str,
    _tag: impl Into<String>,
) -> Result<bool, RichContentError> {
    todo!("M5 TDD: implement add_node_tag after Red-phase verification")
}

pub fn remove_node_tag(
    _doc: &mut MapDocument,
    _node_id: &str,
    _tag: &str,
) -> Result<bool, RichContentError> {
    todo!("M5 TDD: implement remove_node_tag after Red-phase verification")
}

pub fn add_node_attachment(
    _doc: &mut MapDocument,
    _node_id: &str,
    _input: AttachmentInput,
) -> Result<(Attachment, Vec<u8>), RichContentError> {
    todo!("M5 TDD: implement add_node_attachment after Red-phase verification")
}

pub fn remove_node_attachment(
    _doc: &mut MapDocument,
    _node_id: &str,
    _attachment_id: &str,
) -> Result<Attachment, RichContentError> {
    todo!("M5 TDD: implement remove_node_attachment after Red-phase verification")
}
