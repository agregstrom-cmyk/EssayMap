import {
  addChildNode,
  createInitialEssayMap,
  editNodeNote,
  type MapDocumentModel,
} from "./mapState";

export interface ImportOutcome {
  ok: true;
  document: MapDocumentModel;
}

export interface ImportFailure {
  ok: false;
  error: string;
}

export type ImportResult = ImportOutcome | ImportFailure;

interface DraftNode {
  text: string;
  note?: string;
  children: DraftNode[];
}

function stripFilenameStem(filename: string): string {
  const base = filename.split(/[\\/]/).pop() ?? filename;
  const dot = base.lastIndexOf(".");
  const stem = (dot > 0 ? base.slice(0, dot) : base).trim();
  return stem.length > 0 ? stem : "Imported essay";
}

function buildDocFromForest(roots: DraftNode[], fallbackRootTitle: string): ImportResult {
  if (roots.length === 0) {
    return { ok: false, error: "The selected file does not contain any valid items to import." };
  }

  const rootItem: DraftNode =
    roots.length === 1
      ? roots[0]
      : {
          text: fallbackRootTitle,
          children: roots,
        };

  let doc = createInitialEssayMap(rootItem.text);
  if (rootItem.note) {
    doc = editNodeNote(doc, doc.rootNodeId, rootItem.note);
  }

  const attachChildren = (parentId: string, children: DraftNode[]) => {
    for (const child of children) {
      const added = addChildNode(doc, parentId, child.text);
      doc = added.doc;
      if (child.note) {
        doc = editNodeNote(doc, added.newNodeId, child.note);
      }
      attachChildren(added.newNodeId, child.children);
    }
  };

  attachChildren(doc.rootNodeId, rootItem.children);
  return { ok: true, document: doc };
}

function buildForestFromDepthItems(items: { depth: number; text: string }[]): DraftNode[] {
  const roots: DraftNode[] = [];
  const stack: { depth: number; node: DraftNode }[] = [];

  for (const item of items) {
    const node: DraftNode = { text: item.text, children: [] };
    while (stack.length > 0 && stack[stack.length - 1].depth >= item.depth) {
      const completed = stack.pop()!.node;
      if (stack.length > 0) {
        stack[stack.length - 1].node.children.push(completed);
      } else {
        roots.push(completed);
      }
    }
    stack.push({ depth: item.depth, node });
  }

  while (stack.length > 0) {
    const completed = stack.pop()!.node;
    if (stack.length > 0) {
      stack[stack.length - 1].node.children.push(completed);
    } else {
      roots.push(completed);
    }
  }

  return roots;
}

export function importMapJsonText(raw: string): ImportResult {
  try {
    const parsed = JSON.parse(raw) as Partial<MapDocumentModel>;
    if (
      !parsed ||
      parsed.format !== "essaymap" ||
      parsed.version !== 1 ||
      typeof parsed.rootNodeId !== "string" ||
      !Array.isArray(parsed.nodes) ||
      parsed.nodes.length === 0 ||
      !Array.isArray(parsed.edges)
    ) {
      return {
        ok: false,
        error: "This file is not a valid EssayMap v1 JSON document.",
      };
    }
    return {
      ok: true,
      document: {
        format: "essaymap",
        version: 1,
        rootNodeId: parsed.rootNodeId,
        detachedRootIds: Array.isArray(parsed.detachedRootIds) ? parsed.detachedRootIds : [],
        nodes: parsed.nodes,
        edges: parsed.edges,
        view: parsed.view ?? {
          zoom: 1.0,
          viewport: { x: 0, y: 0 },
          collapsedNodeIds: [],
        },
      },
    };
  } catch {
    return {
      ok: false,
      error: "Could not parse this JSON file. Please check the file format and try again.",
    };
  }
}

export function importOpmlText(raw: string, filename: string): ImportResult {
  if (!raw.trim()) {
    return { ok: false, error: "This OPML file is empty." };
  }
  const parser = new DOMParser();
  const xmlDoc = parser.parseFromString(raw, "application/xml");
  if (xmlDoc.querySelector("parsererror")) {
    return {
      ok: false,
      error: "This OPML file is malformed and could not be imported.",
    };
  }
  const body = xmlDoc.querySelector("opml > body");
  if (!body) {
    return {
      ok: false,
      error: "This file does not appear to be a valid OPML 2.0 outline.",
    };
  }

  const convertElement = (el: Element): DraftNode => {
    const text = el.getAttribute("text")?.trim() || "Untitled";
    const note = el.getAttribute("_note")?.trim() || undefined;
    const children = Array.from(el.children)
      .filter((child) => child.tagName.toLowerCase() === "outline")
      .map(convertElement);
    return { text, ...(note ? { note } : {}), children };
  };

  const topOutlines = Array.from(body.children)
    .filter((child) => child.tagName.toLowerCase() === "outline")
    .map(convertElement);

  const headTitle = xmlDoc.querySelector("opml > head > title")?.textContent?.trim();
  return buildDocFromForest(topOutlines, headTitle || stripFilenameStem(filename));
}

export function importMarkdownText(raw: string, filename: string): ImportResult {
  const items: { depth: number; text: string }[] = [];
  let headingDepth = 0;

  for (const rawLine of raw.split(/\r?\n/)) {
    const trimmed = rawLine.trim();
    if (!trimmed) {
      continue;
    }
    const headingMatch = /^(#{1,6})\s+(.+)$/.exec(trimmed);
    if (headingMatch) {
      headingDepth = headingMatch[1].length;
      items.push({ depth: headingDepth, text: headingMatch[2].trim() });
      continue;
    }
    let indentSpaces = 0;
    for (const ch of rawLine) {
      if (ch === " ") {
        indentSpaces += 1;
      } else if (ch === "\t") {
        indentSpaces += 2;
      } else {
        break;
      }
    }
    const listMatch = /^(?:[-*+]|\d+[.)])\s+(.+)$/.exec(trimmed);
    const text = listMatch ? listMatch[1].trim() : trimmed;
    if (text) {
      items.push({ depth: headingDepth + 1 + Math.floor(indentSpaces / 2), text });
    }
  }

  const roots = buildForestFromDepthItems(items);
  return buildDocFromForest(roots, stripFilenameStem(filename));
}

export function importIndentedPlainText(raw: string, filename: string): ImportResult {
  const parsedLines: { indent: number; text: string }[] = [];
  let minPositiveSpaces = Number.POSITIVE_INFINITY;
  let usesTabs = false;

  for (const rawLine of raw.split(/\r?\n/)) {
    const trimmed = rawLine.trim();
    if (!trimmed) {
      continue;
    }
    let tabs = 0;
    while (tabs < rawLine.length && rawLine[tabs] === "\t") {
      tabs += 1;
    }
    if (tabs > 0) {
      usesTabs = true;
      parsedLines.push({ indent: tabs, text: trimmed });
    } else {
      let spaces = 0;
      while (spaces < rawLine.length && rawLine[spaces] === " ") {
        spaces += 1;
      }
      if (spaces > 0) {
        minPositiveSpaces = Math.min(minPositiveSpaces, spaces);
      }
      parsedLines.push({ indent: spaces, text: trimmed });
    }
  }

  const step = usesTabs || !Number.isFinite(minPositiveSpaces) ? 1 : Math.max(1, minPositiveSpaces);
  const items = parsedLines.map((line) => ({
    depth: Math.floor(line.indent / step),
    text: line.text,
  }));
  const roots = buildForestFromDepthItems(items);
  return buildDocFromForest(roots, stripFilenameStem(filename));
}

export function importTextFileByName(raw: string, filename: string): ImportResult {
  const lower = filename.toLowerCase();
  if (lower.endsWith(".json")) {
    return importMapJsonText(raw);
  }
  if (lower.endsWith(".opml") || lower.endsWith(".xml")) {
    return importOpmlText(raw, filename);
  }
  if (lower.endsWith(".md") || lower.endsWith(".markdown")) {
    return importMarkdownText(raw, filename);
  }
  return importIndentedPlainText(raw, filename);
}
