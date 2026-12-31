//! Portable rich-text spans, hyperlink validation, node styling, curated 16-icon set, tags, and attachment helpers.

use std::fmt::Write as _;

use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;

use crate::model::{
    Attachment, AttachmentKind, MapDocument, NodeLink, NodeMetadata, NodeStyle, RichTextSpan,
};
use crate::package::DEFAULT_MAX_ATTACHMENT_BYTES;
use crate::preferences::DEFAULT_FALLBACK_FONT;

pub const MIN_FONT_SIZE: f64 = 8.0;
pub const MAX_FONT_SIZE: f64 = 72.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CuratedIcon {
    pub id: &'static str,
    pub label: &'static str,
}

/// Curated 16-icon WCAG-compliant built-in node icon set (v1.0).
pub const CURATED_ICONS: &[CuratedIcon] = &[
    CuratedIcon {
        id: "thesis",
        label: "Thesis / Question",
    },
    CuratedIcon {
        id: "argument",
        label: "Main Argument",
    },
    CuratedIcon {
        id: "evidence",
        label: "Evidence / Data",
    },
    CuratedIcon {
        id: "quotation",
        label: "Quotation",
    },
    CuratedIcon {
        id: "source",
        label: "Source / Book",
    },
    CuratedIcon {
        id: "counterargument",
        label: "Counterargument",
    },
    CuratedIcon {
        id: "example",
        label: "Example",
    },
    CuratedIcon {
        id: "definition",
        label: "Definition",
    },
    CuratedIcon {
        id: "comparison",
        label: "Comparison",
    },
    CuratedIcon {
        id: "cause-effect",
        label: "Cause & Effect",
    },
    CuratedIcon {
        id: "key-point",
        label: "Key Point",
    },
    CuratedIcon {
        id: "question",
        label: "Question Mark",
    },
    CuratedIcon {
        id: "warning",
        label: "Warning / Gap",
    },
    CuratedIcon {
        id: "verified",
        label: "Verified / Tick",
    },
    CuratedIcon {
        id: "timeline",
        label: "Timeline / Clock",
    },
    CuratedIcon {
        id: "note",
        label: "Note / Idea",
    },
];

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

pub fn validate_url(url: &str) -> Result<(), RichContentError> {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(RichContentError::UnsafeUrl(url.to_string()));
    }

    let lower = trimmed.to_ascii_lowercase();
    let allowed = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .or_else(|| lower.strip_prefix("mailto:"))
        .is_some_and(|rest| !rest.is_empty());

    if !allowed {
        return Err(RichContentError::UnsafeUrl(url.to_string()));
    }

    Ok(())
}

pub fn spans_to_plain_text(spans: &[RichTextSpan]) -> String {
    let mut out = String::new();
    for span in spans {
        out.push_str(&span.text);
    }
    out
}

pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

fn find_node_mut<'a>(
    doc: &'a mut MapDocument,
    node_id: &str,
) -> Result<&'a mut crate::model::Node, RichContentError> {
    doc.nodes
        .iter_mut()
        .find(|node| node.id == node_id)
        .ok_or_else(|| RichContentError::NodeNotFound(node_id.to_string()))
}

pub fn set_node_rich_text(
    doc: &mut MapDocument,
    node_id: &str,
    spans: Vec<RichTextSpan>,
) -> Result<(), RichContentError> {
    for span in &spans {
        if let Some(href) = &span.href {
            validate_url(href)?;
        }
    }

    let node = find_node_mut(doc, node_id)?;
    node.text = spans_to_plain_text(&spans);
    node.rich_text = if spans.is_empty() { None } else { Some(spans) };
    Ok(())
}

pub fn set_node_note_rich_text(
    doc: &mut MapDocument,
    node_id: &str,
    spans: Vec<RichTextSpan>,
) -> Result<(), RichContentError> {
    for span in &spans {
        if let Some(href) = &span.href {
            validate_url(href)?;
        }
    }

    let node = find_node_mut(doc, node_id)?;
    let plain = spans_to_plain_text(&spans);
    if spans.is_empty() || plain.is_empty() {
        node.note = None;
        node.note_rich_text = None;
    } else {
        node.note = Some(plain);
        node.note_rich_text = Some(spans);
    }
    Ok(())
}

pub fn add_node_link(
    doc: &mut MapDocument,
    node_id: &str,
    url: impl Into<String>,
    label: Option<String>,
) -> Result<(), RichContentError> {
    let raw_url = url.into();
    validate_url(&raw_url)?;
    let trimmed_url = raw_url.trim().to_string();
    let trimmed_label = label
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());

    let node = find_node_mut(doc, node_id)?;
    let links = node.links.get_or_insert_with(Vec::new);
    links.push(NodeLink {
        url: trimmed_url,
        label: trimmed_label,
    });
    Ok(())
}

pub fn set_node_style(
    doc: &mut MapDocument,
    node_id: &str,
    mut style: NodeStyle,
) -> Result<(), RichContentError> {
    if let Some(size) = style.font_size
        && (!size.is_finite() || !(MIN_FONT_SIZE..=MAX_FONT_SIZE).contains(&size))
    {
        return Err(RichContentError::InvalidFontSize(size.to_string()));
    }

    if style.font_family.is_some()
        && style
            .fallback_font
            .as_deref()
            .is_none_or(|fallback| fallback.trim().is_empty())
    {
        style.fallback_font = Some(DEFAULT_FALLBACK_FONT.to_string());
    }

    let node = find_node_mut(doc, node_id)?;
    node.style = Some(style);
    Ok(())
}

pub fn set_node_icon(
    doc: &mut MapDocument,
    node_id: &str,
    icon: Option<&str>,
) -> Result<(), RichContentError> {
    if let Some(icon_id) = icon
        && !CURATED_ICONS.iter().any(|entry| entry.id == icon_id)
    {
        return Err(RichContentError::UnknownIcon(icon_id.to_string()));
    }

    let node = find_node_mut(doc, node_id)?;
    node.icon = icon.map(ToOwned::to_owned);
    Ok(())
}

pub fn add_node_tag(
    doc: &mut MapDocument,
    node_id: &str,
    tag: impl Into<String>,
) -> Result<bool, RichContentError> {
    let trimmed = tag.into().trim().to_string();
    if trimmed.is_empty() {
        return Ok(false);
    }

    let node = find_node_mut(doc, node_id)?;
    let metadata = node.metadata.get_or_insert_with(NodeMetadata::default);
    let tags = metadata.tags.get_or_insert_with(Vec::new);
    if tags
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(&trimmed))
    {
        return Ok(false);
    }
    tags.push(trimmed);
    Ok(true)
}

pub fn remove_node_tag(
    doc: &mut MapDocument,
    node_id: &str,
    tag: &str,
) -> Result<bool, RichContentError> {
    let trimmed = tag.trim();
    let node = find_node_mut(doc, node_id)?;
    let Some(metadata) = node.metadata.as_mut() else {
        return Ok(false);
    };
    let Some(tags) = metadata.tags.as_mut() else {
        return Ok(false);
    };

    let before = tags.len();
    tags.retain(|existing| !existing.eq_ignore_ascii_case(trimmed));
    Ok(tags.len() < before)
}

fn sanitise_display_filename(raw: &str) -> Result<(String, Option<String>), RichContentError> {
    let no_nul = raw.replace('\0', "");
    let basename = no_nul
        .split(['/', '\\'])
        .rfind(|seg| !seg.is_empty() && *seg != "." && *seg != "..")
        .unwrap_or("")
        .replace("..", "")
        .replace(':', "")
        .trim()
        .to_string();

    if basename.is_empty() {
        return Err(RichContentError::InvalidFilename(raw.to_string()));
    }

    let ext = basename
        .rsplit_once('.')
        .map(|(_, ext_part)| {
            ext_part
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                .take(12)
                .collect::<String>()
                .to_ascii_lowercase()
        })
        .filter(|e| !e.is_empty());

    Ok((basename, ext))
}

pub fn add_node_attachment(
    doc: &mut MapDocument,
    node_id: &str,
    input: AttachmentInput,
) -> Result<(Attachment, Vec<u8>), RichContentError> {
    let size_bytes = input.bytes.len() as u64;
    if size_bytes > DEFAULT_MAX_ATTACHMENT_BYTES {
        return Err(RichContentError::AttachmentTooLarge {
            filename: input.filename,
            size_bytes,
            limit_bytes: DEFAULT_MAX_ATTACHMENT_BYTES,
        });
    }

    let (safe_filename, safe_ext) = sanitise_display_filename(&input.filename)?;
    let attachment_id = format!("att_{}", Uuid::new_v4().simple());
    let asset_path = match safe_ext {
        Some(ext) => format!("assets/{attachment_id}.{ext}"),
        None => format!("assets/{attachment_id}"),
    };
    let sha256 = compute_sha256_hex(&input.bytes);
    let alt_text = input
        .alt_text
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());

    let attachment = Attachment {
        id: attachment_id,
        kind: input.kind,
        filename: safe_filename,
        asset_path,
        mime_type: if input.mime_type.trim().is_empty() {
            "application/octet-stream".to_string()
        } else {
            input.mime_type.trim().to_string()
        },
        size_bytes,
        alt_text,
        sha256: Some(sha256),
    };

    let node = find_node_mut(doc, node_id)?;
    let attachments = node.attachments.get_or_insert_with(Vec::new);
    attachments.push(attachment.clone());

    Ok((attachment, input.bytes))
}

pub fn remove_node_attachment(
    doc: &mut MapDocument,
    node_id: &str,
    attachment_id: &str,
) -> Result<Attachment, RichContentError> {
    let node = find_node_mut(doc, node_id)?;
    let Some(attachments) = node.attachments.as_mut() else {
        return Err(RichContentError::AttachmentNotFound(
            attachment_id.to_string(),
        ));
    };

    let Some(pos) = attachments.iter().position(|att| att.id == attachment_id) else {
        return Err(RichContentError::AttachmentNotFound(
            attachment_id.to_string(),
        ));
    };

    Ok(attachments.remove(pos))
}
