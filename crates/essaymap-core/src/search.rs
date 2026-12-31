//! In-map Find & Replace and 100% offline full-text Library Search.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::library::{LibraryConfig, LibraryError, scan_library};
use crate::model::MapDocument;
use crate::package::load_package;
use crate::rich_content::spans_to_plain_text;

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

fn contains_literal(haystack: &str, query: &str, case_sensitive: bool) -> bool {
    if case_sensitive {
        haystack.contains(query)
    } else {
        haystack.to_lowercase().contains(&query.to_lowercase())
    }
}

fn replace_literal(
    haystack: &str,
    query: &str,
    replacement: &str,
    case_sensitive: bool,
) -> (String, usize) {
    if query.is_empty() {
        return (haystack.to_string(), 0);
    }
    if case_sensitive {
        let count = haystack.matches(query).count();
        if count == 0 {
            return (haystack.to_string(), 0);
        }
        return (haystack.replace(query, replacement), count);
    }

    let hay_chars: Vec<char> = haystack.chars().collect();
    let query_lower: Vec<char> = query.to_lowercase().chars().collect();
    let q_len = query_lower.len();
    if q_len == 0 || hay_chars.len() < q_len {
        return (haystack.to_string(), 0);
    }

    let mut out = String::with_capacity(haystack.len());
    let mut count = 0;
    let mut idx = 0;

    while idx < hay_chars.len() {
        if idx + q_len <= hay_chars.len() {
            let slice_lower: Vec<char> = hay_chars[idx..idx + q_len]
                .iter()
                .flat_map(|c| c.to_lowercase())
                .collect();
            if slice_lower == query_lower {
                out.push_str(replacement);
                count += 1;
                idx += q_len;
                continue;
            }
        }
        out.push(hay_chars[idx]);
        idx += 1;
    }

    (out, count)
}

pub fn find_in_document(
    doc: &MapDocument,
    query: &str,
    options: SearchOptions,
) -> Vec<SearchMatch> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let mut matches = Vec::new();
    for node in &doc.nodes {
        if contains_literal(&node.text, trimmed, options.case_sensitive) {
            matches.push(SearchMatch {
                node_id: node.id.clone(),
                field: MatchField::Title,
                matched_text: node.text.clone(),
            });
        }
        if let Some(note) = &node.note
            && contains_literal(note, trimmed, options.case_sensitive)
        {
            matches.push(SearchMatch {
                node_id: node.id.clone(),
                field: MatchField::Note,
                matched_text: note.clone(),
            });
        }
        if let Some(tags) = node.metadata.as_ref().and_then(|m| m.tags.as_deref()) {
            for tag in tags {
                if contains_literal(tag, trimmed, options.case_sensitive) {
                    matches.push(SearchMatch {
                        node_id: node.id.clone(),
                        field: MatchField::Tag,
                        matched_text: tag.clone(),
                    });
                }
            }
        }
        if let Some(links) = node.links.as_deref() {
            for link in links {
                let candidate = link.label.as_deref().unwrap_or(&link.url);
                if contains_literal(candidate, trimmed, options.case_sensitive)
                    || contains_literal(&link.url, trimmed, options.case_sensitive)
                {
                    matches.push(SearchMatch {
                        node_id: node.id.clone(),
                        field: MatchField::Link,
                        matched_text: candidate.to_string(),
                    });
                }
            }
        }
    }

    matches
}

pub fn replace_in_document(
    doc: &mut MapDocument,
    query: &str,
    replacement: &str,
    options: SearchOptions,
    target_node_id: Option<&str>,
) -> usize {
    if query.trim().is_empty() {
        return 0;
    }

    let mut total_replaced = 0;

    for node in &mut doc.nodes {
        if target_node_id.is_some_and(|target| target != node.id) {
            continue;
        }

        if let Some(spans) = node.rich_text.as_mut() {
            let mut span_replaced = 0;
            for span in spans.iter_mut() {
                let (next_text, count) =
                    replace_literal(&span.text, query, replacement, options.case_sensitive);
                if count > 0 {
                    span.text = next_text;
                    span_replaced += count;
                }
            }
            if span_replaced > 0 {
                node.text = spans_to_plain_text(spans);
                total_replaced += span_replaced;
            }
        } else {
            let (next_text, count) =
                replace_literal(&node.text, query, replacement, options.case_sensitive);
            if count > 0 {
                node.text = next_text;
                total_replaced += count;
            }
        }

        if let Some(note_spans) = node.note_rich_text.as_mut() {
            let mut span_replaced = 0;
            for span in note_spans.iter_mut() {
                let (next_text, count) =
                    replace_literal(&span.text, query, replacement, options.case_sensitive);
                if count > 0 {
                    span.text = next_text;
                    span_replaced += count;
                }
            }
            if span_replaced > 0 {
                node.note = Some(spans_to_plain_text(note_spans));
                total_replaced += span_replaced;
            }
        } else if let Some(note) = node.note.as_mut() {
            let (next_note, count) =
                replace_literal(note, query, replacement, options.case_sensitive);
            if count > 0 {
                *note = next_note;
                total_replaced += count;
            }
        }
    }

    total_replaced
}

pub fn search_library(
    config: &LibraryConfig,
    query: &str,
    options: SearchOptions,
) -> Result<Vec<LibrarySearchHit>, LibraryError> {
    if query.trim().is_empty() {
        return Ok(Vec::new());
    }

    let entries = scan_library(config)?;
    let mut hits = Vec::new();

    for entry in entries {
        if let Ok(loaded) = load_package(&entry.path) {
            let doc_matches = find_in_document(&loaded.document, query, options);
            if let Some(first_match) = doc_matches.into_iter().next() {
                hits.push(LibrarySearchHit {
                    doc_id: entry.doc_id,
                    title: entry.title,
                    path: entry.path,
                    node_id: first_match.node_id,
                    field: first_match.field,
                    snippet: first_match.matched_text,
                });
            }
        }
    }

    Ok(hits)
}
