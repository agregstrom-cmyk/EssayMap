//! Markdown (.md) structured outline exporter.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::export::ExportReport;
use crate::model::{Edge, MapDocument, Node};
use crate::ops::{OutlineItem, project_outline};
use crate::rich_content::CURATED_ICONS;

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

fn escape_markdown(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' | '*' | '_' | '[' | ']' | '#' | '`' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

fn project_subtree(doc: &MapDocument, start_id: &str) -> Vec<OutlineItem> {
    let nodes_by_id: HashMap<&str, &Node> = doc.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut children: HashMap<&str, Vec<(u32, &str)>> = HashMap::new();
    for edge in &doc.edges {
        if let Edge::Child {
            source,
            target,
            order,
            ..
        } = edge
        {
            children
                .entry(source.as_str())
                .or_default()
                .push((*order, target.as_str()));
        }
    }
    for kids in children.values_mut() {
        kids.sort_by_key(|(order, target)| (*order, *target));
    }

    let mut out = Vec::new();
    let mut visited = HashSet::new();

    fn walk<'a>(
        id: &'a str,
        level: usize,
        pos: usize,
        total: usize,
        nodes_by_id: &HashMap<&'a str, &'a Node>,
        children: &HashMap<&'a str, Vec<(u32, &'a str)>>,
        visited: &mut HashSet<&'a str>,
        out: &mut Vec<OutlineItem>,
    ) {
        if !visited.insert(id) {
            return;
        }
        let Some(node) = nodes_by_id.get(id) else {
            return;
        };
        out.push(OutlineItem {
            node_id: node.id.clone(),
            text: node.text.clone(),
            level,
            sibling_position: pos,
            sibling_count: total,
            is_detached: false,
        });
        if let Some(kids) = children.get(id) {
            let count = kids.len();
            for (idx, (_, child_id)) in kids.iter().enumerate() {
                walk(
                    child_id,
                    level + 1,
                    idx + 1,
                    count,
                    nodes_by_id,
                    children,
                    visited,
                    out,
                );
            }
        }
    }

    walk(
        start_id,
        0,
        1,
        1,
        &nodes_by_id,
        &children,
        &mut visited,
        &mut out,
    );
    out
}

fn format_item_text(node: &Node, include_tags_and_icons: bool) -> String {
    let base = escape_markdown(&node.text);
    if !include_tags_and_icons {
        return base;
    }
    let mut parts = Vec::new();
    if let Some(icon_id) = node.icon.as_deref()
        && let Some(icon) = CURATED_ICONS.iter().find(|entry| entry.id == icon_id)
    {
        parts.push(format!("\\[{}\\]", escape_markdown(icon.label)));
    }
    parts.push(base);
    if let Some(tags) = node.metadata.as_ref().and_then(|m| m.tags.as_deref())
        && !tags.is_empty()
    {
        parts.push(format!("(Tags: {})", tags.join(", ")));
    }
    parts.join(" ")
}

pub fn export_markdown(
    doc: &MapDocument,
    options: &MarkdownExportOptions,
) -> (String, ExportReport) {
    let nodes_by_id: HashMap<&str, &Node> = doc.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let (main_items, detached_items): (Vec<OutlineItem>, Vec<OutlineItem>) = match &options.preset {
        MarkdownPreset::SelectedBranch { root_node_id } => {
            (project_subtree(doc, root_node_id), Vec::new())
        }
        MarkdownPreset::HeadingsAndBullets | MarkdownPreset::BulletList => {
            let all = project_outline(doc);
            let main = all.iter().filter(|i| !i.is_detached).cloned().collect();
            let detached = if options.include_detached {
                all.into_iter().filter(|i| i.is_detached).collect()
            } else {
                Vec::new()
            };
            (main, detached)
        }
    };

    let bullet_only = matches!(options.preset, MarkdownPreset::BulletList);
    let mut lines: Vec<String> = Vec::new();

    for item in &main_items {
        let Some(node) = nodes_by_id.get(item.node_id.as_str()) else {
            continue;
        };
        let text = format_item_text(node, options.include_tags_and_icons);
        if item.level == 0 {
            lines.push(format!("# {text}"));
        } else if bullet_only {
            let indent = "  ".repeat(item.level - 1);
            lines.push(format!("{indent}- {text}"));
        } else if item.level <= 5 {
            let hashes = "#".repeat(item.level + 1);
            lines.push(format!("{hashes} {text}"));
        } else {
            let indent = "  ".repeat(item.level - 6);
            lines.push(format!("{indent}- {text}"));
        }

        if options.include_notes
            && let Some(note) = node.note.as_deref()
            && !note.trim().is_empty()
        {
            lines.push(format!("> Note: {}", escape_markdown(note)));
        }
    }

    if !detached_items.is_empty() {
        lines.push(String::new());
        lines.push("## Unlinked ideas".to_string());
        for item in &detached_items {
            let Some(node) = nodes_by_id.get(item.node_id.as_str()) else {
                continue;
            };
            let indent = "  ".repeat(item.level);
            let text = format_item_text(node, options.include_tags_and_icons);
            lines.push(format!("{indent}- {text}"));
            if options.include_notes
                && let Some(note) = node.note.as_deref()
                && !note.trim().is_empty()
            {
                lines.push(format!("{indent}  > Note: {}", escape_markdown(note)));
            }
        }
    }

    if options.include_cross_links {
        let links: Vec<String> = doc
            .edges
            .iter()
            .filter_map(|edge| match edge {
                Edge::CrossLink {
                    source,
                    target,
                    label,
                    ..
                } => {
                    let src = nodes_by_id
                        .get(source.as_str())
                        .map_or(source.as_str(), |n| n.text.as_str());
                    let tgt = nodes_by_id
                        .get(target.as_str())
                        .map_or(target.as_str(), |n| n.text.as_str());
                    let line = match label.as_deref() {
                        Some(lbl) if !lbl.trim().is_empty() => {
                            format!(
                                "- {} → {}: {}",
                                escape_markdown(src),
                                escape_markdown(tgt),
                                escape_markdown(lbl)
                            )
                        }
                        _ => format!("- {} → {}", escape_markdown(src), escape_markdown(tgt)),
                    };
                    Some(line)
                }
                Edge::Child { .. } => None,
            })
            .collect();
        if !links.is_empty() {
            lines.push(String::new());
            lines.push("## Cross-links".to_string());
            lines.extend(links);
        }
    }

    let exported_nodes = main_items.len() + detached_items.len();
    let summary = format!("Exported {exported_nodes} nodes to Markdown (.md) successfully.");
    (
        lines.join("\n"),
        ExportReport {
            exported_nodes,
            warnings: Vec::new(),
            summary,
        },
    )
}
