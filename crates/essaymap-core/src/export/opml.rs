//! OPML 2.0 structured outline exporter.

use std::collections::{HashMap, HashSet};

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use serde::{Deserialize, Serialize};

use crate::export::ExportReport;
use crate::export::docx::ExportError;
use crate::model::{Edge, MapDocument, Node};

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpmlExportOptions {
    pub include_notes: bool,
    pub include_detached: bool,
}

fn write_outline_recursive<'a>(
    writer: &mut Writer<Vec<u8>>,
    node_id: &'a str,
    nodes_by_id: &HashMap<&'a str, &'a Node>,
    children_by_parent: &HashMap<&'a str, Vec<(u32, &'a str)>>,
    options: &OpmlExportOptions,
    visited: &mut HashSet<&'a str>,
    count: &mut usize,
) -> Result<(), ExportError> {
    if !visited.insert(node_id) {
        return Ok(());
    }
    let Some(node) = nodes_by_id.get(node_id) else {
        return Ok(());
    };
    *count += 1;

    let map_err = |e: std::io::Error| ExportError::Xml(e.to_string());
    let mut el = BytesStart::new("outline");
    el.push_attribute(("text", node.text.as_str()));
    if options.include_notes
        && let Some(note) = node.note.as_deref()
        && !note.trim().is_empty()
    {
        el.push_attribute(("_note", note));
    }

    let kids = children_by_parent
        .get(node_id)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    if kids.is_empty() {
        writer.write_event(Event::Empty(el)).map_err(map_err)?;
    } else {
        writer.write_event(Event::Start(el)).map_err(map_err)?;
        for (_, child_id) in kids {
            write_outline_recursive(
                writer,
                child_id,
                nodes_by_id,
                children_by_parent,
                options,
                visited,
                count,
            )?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("outline")))
            .map_err(map_err)?;
    }
    Ok(())
}

pub fn export_opml(
    doc: &MapDocument,
    options: &OpmlExportOptions,
) -> Result<(String, ExportReport), ExportError> {
    let nodes_by_id: HashMap<&str, &Node> = doc.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut children_by_parent: HashMap<&str, Vec<(u32, &str)>> = HashMap::new();
    for edge in &doc.edges {
        if let Edge::Child {
            source,
            target,
            order,
            ..
        } = edge
        {
            children_by_parent
                .entry(source.as_str())
                .or_default()
                .push((*order, target.as_str()));
        }
    }
    for kids in children_by_parent.values_mut() {
        kids.sort_by_key(|(order, target)| (*order, *target));
    }

    let title = nodes_by_id
        .get(doc.root_node_id.as_str())
        .map_or("Untitled essay", |n| n.text.as_str());

    let mut writer = Writer::new(Vec::new());
    let map_err = |e: std::io::Error| ExportError::Xml(e.to_string());

    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))
        .map_err(map_err)?;

    let mut opml = BytesStart::new("opml");
    opml.push_attribute(("version", "2.0"));
    writer.write_event(Event::Start(opml)).map_err(map_err)?;

    writer
        .write_event(Event::Start(BytesStart::new("head")))
        .map_err(map_err)?;
    writer
        .write_event(Event::Start(BytesStart::new("title")))
        .map_err(map_err)?;
    writer
        .write_event(Event::Text(BytesText::new(title)))
        .map_err(map_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("title")))
        .map_err(map_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("head")))
        .map_err(map_err)?;

    writer
        .write_event(Event::Start(BytesStart::new("body")))
        .map_err(map_err)?;

    let mut visited = HashSet::new();
    let mut exported_nodes = 0usize;
    write_outline_recursive(
        &mut writer,
        &doc.root_node_id,
        &nodes_by_id,
        &children_by_parent,
        options,
        &mut visited,
        &mut exported_nodes,
    )?;

    if options.include_detached && !doc.detached_root_ids.is_empty() {
        let mut group = BytesStart::new("outline");
        group.push_attribute(("text", "Unlinked ideas"));
        writer.write_event(Event::Start(group)).map_err(map_err)?;
        for det_root in &doc.detached_root_ids {
            write_outline_recursive(
                &mut writer,
                det_root,
                &nodes_by_id,
                &children_by_parent,
                options,
                &mut visited,
                &mut exported_nodes,
            )?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("outline")))
            .map_err(map_err)?;
    }

    writer
        .write_event(Event::End(BytesEnd::new("body")))
        .map_err(map_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("opml")))
        .map_err(map_err)?;

    let xml =
        String::from_utf8(writer.into_inner()).map_err(|e| ExportError::Xml(e.to_string()))?;
    let summary = format!("Exported {exported_nodes} nodes to OPML (.opml) successfully.");
    Ok((
        xml,
        ExportReport {
            exported_nodes,
            warnings: Vec::new(),
            summary,
        },
    ))
}
