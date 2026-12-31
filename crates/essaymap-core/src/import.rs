//! Importers for canonical map.json, OPML 2.0, Markdown, and indented plain text.

use std::path::Path;

use quick_xml::Reader;
use quick_xml::events::Event;
use thiserror::Error;

use crate::invariants::{InvariantViolation, validate_invariants};
use crate::model::{MapDocument, RichTextSpan};
use crate::ops::add_child;
use crate::rich_content::set_node_note_rich_text;
use crate::schema::{SchemaValidationError, validate_map_json_str};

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

fn filename_stem_or_default(filename: &str) -> String {
    let stem = Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    stem.unwrap_or("Imported essay").to_string()
}

pub fn import_map_json(raw_json: &str) -> Result<MapDocument, ImportError> {
    validate_map_json_str(raw_json)?;
    let doc = MapDocument::from_json_str(raw_json).map_err(SchemaValidationError::InvalidJson)?;
    validate_invariants(&doc).map_err(ImportError::Invariants)?;
    Ok(doc)
}

#[derive(Debug)]
struct DraftTreeNode {
    text: String,
    note: Option<String>,
    children: Vec<DraftTreeNode>,
}

fn build_document_from_forest(
    roots: Vec<DraftTreeNode>,
    fallback_root_title: String,
) -> Result<MapDocument, ImportError> {
    if roots.is_empty() {
        return Err(ImportError::EmptyInput);
    }

    let root_node = if roots.len() == 1 {
        roots.into_iter().next().unwrap()
    } else {
        DraftTreeNode {
            text: fallback_root_title,
            note: None,
            children: roots,
        }
    };

    let mut doc = MapDocument::new_essay(root_node.text);
    let root_id = doc.root_node_id.clone();

    if let Some(note) = root_node.note
        && !note.trim().is_empty()
    {
        let _ = set_node_note_rich_text(
            &mut doc,
            &root_id,
            vec![RichTextSpan {
                text: note,
                bold: None,
                italic: None,
                underline: None,
                colour: None,
                highlight: None,
                href: None,
            }],
        );
    }

    fn insert_children(doc: &mut MapDocument, parent_id: &str, children: Vec<DraftTreeNode>) {
        for child in children {
            if let Ok(child_id) = add_child(doc, parent_id, child.text) {
                if let Some(note) = child.note
                    && !note.trim().is_empty()
                {
                    let _ = set_node_note_rich_text(
                        doc,
                        &child_id,
                        vec![RichTextSpan {
                            text: note,
                            bold: None,
                            italic: None,
                            underline: None,
                            colour: None,
                            highlight: None,
                            href: None,
                        }],
                    );
                }
                insert_children(doc, &child_id, child.children);
            }
        }
    }

    insert_children(&mut doc, &root_id, root_node.children);
    validate_invariants(&doc).map_err(ImportError::Invariants)?;
    let json = doc
        .to_json_string_pretty()
        .map_err(SchemaValidationError::InvalidJson)?;
    validate_map_json_str(&json)?;
    Ok(doc)
}

pub fn import_opml(raw_opml: &str, filename: &str) -> Result<MapDocument, ImportError> {
    if raw_opml.trim().is_empty() {
        return Err(ImportError::EmptyInput);
    }

    let mut reader = Reader::from_str(raw_opml);
    let mut buf = Vec::new();
    let mut tag_stack: Vec<String> = Vec::new();
    let mut outline_stack: Vec<DraftTreeNode> = Vec::new();
    let mut top_outlines: Vec<DraftTreeNode> = Vec::new();
    let mut in_title = false;
    let mut head_title: Option<String> = None;

    let parse_outline_attrs =
        |e: &quick_xml::events::BytesStart<'_>| -> Result<(String, Option<String>), ImportError> {
            let mut text = String::new();
            let mut note: Option<String> = None;
            for attr in e.attributes() {
                let attr = attr.map_err(|err| ImportError::Xml(err.to_string()))?;
                let key = String::from_utf8_lossy(attr.key.as_ref()).to_string();
                let val = attr
                    .unescape_value()
                    .map_err(|err| ImportError::Xml(err.to_string()))?
                    .into_owned();
                if key == "text" {
                    text = val;
                } else if key == "_note" {
                    note = Some(val);
                }
            }
            if text.trim().is_empty() {
                text = "Untitled".to_string();
            }
            Ok((text, note))
        };

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                tag_stack.push(name.clone());
                if name == "title" {
                    in_title = true;
                } else if name == "outline" {
                    let (text, note) = parse_outline_attrs(&e)?;
                    outline_stack.push(DraftTreeNode {
                        text,
                        note,
                        children: Vec::new(),
                    });
                }
            }
            Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name == "outline" {
                    let (text, note) = parse_outline_attrs(&e)?;
                    let node = DraftTreeNode {
                        text,
                        note,
                        children: Vec::new(),
                    };
                    if let Some(parent) = outline_stack.last_mut() {
                        parent.children.push(node);
                    } else {
                        top_outlines.push(node);
                    }
                }
            }
            Ok(Event::Text(t)) => {
                if in_title {
                    let val = t
                        .unescape()
                        .map_err(|err| ImportError::Xml(err.to_string()))?
                        .trim()
                        .to_string();
                    if !val.is_empty() {
                        head_title = Some(val);
                    }
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                match tag_stack.pop() {
                    Some(open) if open == name => {}
                    Some(open) => {
                        return Err(ImportError::Xml(format!(
                            "mismatched closing tag </{name}> for <{open}>"
                        )));
                    }
                    None => {
                        return Err(ImportError::Xml(format!(
                            "unexpected closing tag </{name}>"
                        )));
                    }
                }
                if name == "title" {
                    in_title = false;
                } else if name == "outline"
                    && let Some(finished) = outline_stack.pop()
                {
                    if let Some(parent) = outline_stack.last_mut() {
                        parent.children.push(finished);
                    } else {
                        top_outlines.push(finished);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(err) => return Err(ImportError::Xml(err.to_string())),
        }
        buf.clear();
    }

    if !tag_stack.is_empty() {
        return Err(ImportError::Xml(format!(
            "unclosed XML tag(s): {}",
            tag_stack.join(", ")
        )));
    }

    let fallback = head_title.unwrap_or_else(|| filename_stem_or_default(filename));
    build_document_from_forest(top_outlines, fallback)
}

fn build_forest_from_depth_items(items: Vec<(usize, String)>) -> Vec<DraftTreeNode> {
    let mut roots: Vec<DraftTreeNode> = Vec::new();
    let mut stack: Vec<(usize, DraftTreeNode)> = Vec::new();

    for (depth, text) in items {
        let node = DraftTreeNode {
            text,
            note: None,
            children: Vec::new(),
        };
        while let Some(&(top_depth, _)) = stack.last() {
            if top_depth >= depth {
                let (_, completed) = stack.pop().unwrap();
                if let Some((_, parent)) = stack.last_mut() {
                    parent.children.push(completed);
                } else {
                    roots.push(completed);
                }
            } else {
                break;
            }
        }
        stack.push((depth, node));
    }

    while let Some((_, completed)) = stack.pop() {
        if let Some((_, parent)) = stack.last_mut() {
            parent.children.push(completed);
        } else {
            roots.push(completed);
        }
    }

    roots
}

fn strip_list_marker(trimmed: &str) -> Option<&str> {
    if let Some(rest) = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
        .or_else(|| trimmed.strip_prefix("+ "))
    {
        return Some(rest.trim());
    }
    let digits_len = trimmed.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits_len > 0 {
        let after = &trimmed[digits_len..];
        if let Some(rest) = after
            .strip_prefix(". ")
            .or_else(|| after.strip_prefix(") "))
        {
            return Some(rest.trim());
        }
    }
    None
}

pub fn import_markdown(raw_markdown: &str, filename: &str) -> Result<MapDocument, ImportError> {
    let mut items: Vec<(usize, String)> = Vec::new();
    let mut current_heading_depth: usize = 0;

    for raw_line in raw_markdown.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let hashes = trimmed.chars().take_while(|&c| c == '#').count();
        if (1..=6).contains(&hashes) && trimmed.as_bytes().get(hashes) == Some(&b' ') {
            let title = trimmed[hashes..].trim().to_string();
            if !title.is_empty() {
                current_heading_depth = hashes;
                items.push((hashes, title));
            }
            continue;
        }

        let leading_spaces = raw_line
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .map(|c| if c == '\t' { 2 } else { 1 })
            .sum::<usize>();

        if let Some(text) = strip_list_marker(trimmed) {
            if !text.is_empty() {
                let depth = current_heading_depth + 1 + (leading_spaces / 2);
                items.push((depth, text.to_string()));
            }
        } else {
            let depth = current_heading_depth + 1 + (leading_spaces / 2);
            items.push((depth, trimmed.to_string()));
        }
    }

    if items.is_empty() {
        return Err(ImportError::EmptyInput);
    }

    let roots = build_forest_from_depth_items(items);
    build_document_from_forest(roots, filename_stem_or_default(filename))
}

pub fn import_indented_text(raw_text: &str, filename: &str) -> Result<MapDocument, ImportError> {
    let mut raw_lines: Vec<(usize, String)> = Vec::new();
    let mut min_positive_spaces = usize::MAX;
    let mut uses_tabs = false;

    for line in raw_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let tab_count = line.chars().take_while(|&c| c == '\t').count();
        if tab_count > 0 {
            uses_tabs = true;
            raw_lines.push((tab_count, trimmed.to_string()));
        } else {
            let space_count = line.chars().take_while(|&c| c == ' ').count();
            if space_count > 0 {
                min_positive_spaces = min_positive_spaces.min(space_count);
            }
            raw_lines.push((space_count, trimmed.to_string()));
        }
    }

    if raw_lines.is_empty() {
        return Err(ImportError::EmptyInput);
    }

    let step = if uses_tabs || min_positive_spaces == usize::MAX {
        1
    } else {
        min_positive_spaces.max(1)
    };

    let items: Vec<(usize, String)> = raw_lines
        .into_iter()
        .map(|(indent, text)| (indent / step, text))
        .collect();

    let roots = build_forest_from_depth_items(items);
    build_document_from_forest(roots, filename_stem_or_default(filename))
}
