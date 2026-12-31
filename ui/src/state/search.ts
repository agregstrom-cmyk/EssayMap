import type { MapDocumentModel } from "./mapState";

export interface DocumentSearchMatch {
  nodeId: string;
  field: "title" | "note" | "tag" | "link";
  matchedText: string;
}

function containsLiteral(haystack: string, query: string, caseSensitive: boolean): boolean {
  if (caseSensitive) {
    return haystack.includes(query);
  }
  return haystack.toLowerCase().includes(query.toLowerCase());
}

function replaceLiteral(
  haystack: string,
  query: string,
  replacement: string,
  caseSensitive: boolean,
): { text: string; count: number } {
  if (!query) {
    return { text: haystack, count: 0 };
  }
  if (caseSensitive) {
    const parts = haystack.split(query);
    if (parts.length === 1) {
      return { text: haystack, count: 0 };
    }
    return { text: parts.join(replacement), count: parts.length - 1 };
  }

  const lowerHay = haystack.toLowerCase();
  const lowerQuery = query.toLowerCase();
  const qLen = lowerQuery.length;
  let out = "";
  let pos = 0;
  let count = 0;

  while (pos < haystack.length) {
    const found = lowerHay.indexOf(lowerQuery, pos);
    if (found === -1) {
      out += haystack.slice(pos);
      break;
    }
    out += haystack.slice(pos, found) + replacement;
    pos = found + qLen;
    count += 1;
  }

  return { text: out, count };
}

export function findInDocument(
  doc: MapDocumentModel,
  query: string,
  caseSensitive = false,
): DocumentSearchMatch[] {
  const trimmed = query.trim();
  if (!trimmed) {
    return [];
  }

  const matches: DocumentSearchMatch[] = [];
  for (const node of doc.nodes) {
    if (containsLiteral(node.text, trimmed, caseSensitive)) {
      matches.push({ nodeId: node.id, field: "title", matchedText: node.text });
    }
    if (node.note && containsLiteral(node.note, trimmed, caseSensitive)) {
      matches.push({ nodeId: node.id, field: "note", matchedText: node.note });
    }
    for (const tag of node.metadata?.tags ?? []) {
      if (containsLiteral(tag, trimmed, caseSensitive)) {
        matches.push({ nodeId: node.id, field: "tag", matchedText: tag });
      }
    }
    for (const link of node.links ?? []) {
      const candidate = link.label || link.url;
      if (
        containsLiteral(candidate, trimmed, caseSensitive) ||
        containsLiteral(link.url, trimmed, caseSensitive)
      ) {
        matches.push({ nodeId: node.id, field: "link", matchedText: candidate });
      }
    }
  }
  return matches;
}

export function replaceInDocument(
  doc: MapDocumentModel,
  query: string,
  replacement: string,
  caseSensitive = false,
  targetNodeId?: string,
): { doc: MapDocumentModel; replacedCount: number } {
  const trimmed = query.trim();
  if (!trimmed) {
    return { doc, replacedCount: 0 };
  }

  let replacedCount = 0;
  const nextNodes = doc.nodes.map((node) => {
    if (targetNodeId && node.id !== targetNodeId) {
      return node;
    }

    let updated = node;
    const titleRes = replaceLiteral(node.text, query, replacement, caseSensitive);
    if (titleRes.count > 0) {
      replacedCount += titleRes.count;
      updated = {
        ...updated,
        text: titleRes.text,
        ...(updated.richText
          ? {
              richText: updated.richText.map((span) => ({
                ...span,
                text: replaceLiteral(span.text, query, replacement, caseSensitive).text,
              })),
            }
          : {}),
      };
    }

    if (updated.note) {
      const noteRes = replaceLiteral(updated.note, query, replacement, caseSensitive);
      if (noteRes.count > 0) {
        replacedCount += noteRes.count;
        updated = {
          ...updated,
          note: noteRes.text,
          ...(updated.noteRichText
            ? {
                noteRichText: updated.noteRichText.map((span) => ({
                  ...span,
                  text: replaceLiteral(span.text, query, replacement, caseSensitive).text,
                })),
              }
            : {}),
        };
      }
    }

    return updated;
  });

  if (replacedCount === 0) {
    return { doc, replacedCount: 0 };
  }

  return {
    doc: { ...doc, nodes: nextNodes },
    replacedCount,
  };
}
