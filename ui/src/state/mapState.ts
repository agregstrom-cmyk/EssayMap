import { getCuratedIcon } from "./richContent";

export interface Position {
  x: number;
  y: number;
}

export interface RichTextSpanModel {
  text: string;
  bold?: boolean;
  italic?: boolean;
  underline?: boolean;
  colour?: string;
  highlight?: string;
  href?: string;
}

export interface NodeLinkModel {
  url: string;
  label?: string;
}

export interface NodeAttachmentModel {
  id: string;
  kind: "image" | "file";
  filename: string;
  assetPath: string;
  mimeType: string;
  sizeBytes: number;
  altText?: string;
  previewUrl?: string;
}

export type NodeShapeModel = "rounded" | "rectangle" | "pill" | "stadium" | "underline";
export type TextAlignmentModel = "left" | "centre" | "right";

export interface NodeStyleModel {
  fontFamily?: string;
  fallbackFont?: string;
  fontSize?: number;
  alignment?: TextAlignmentModel;
  shape?: NodeShapeModel;
  colour?: string;
  fillColour?: string;
  borderColour?: string;
  bold?: boolean;
}

export interface NodeMetadataModel {
  tags?: string[];
  createdAt?: string;
  updatedAt?: string;
}

export interface MapNode {
  id: string;
  text: string;
  richText?: RichTextSpanModel[];
  note?: string;
  noteRichText?: RichTextSpanModel[];
  links?: NodeLinkModel[];
  attachments?: NodeAttachmentModel[];
  icon?: string | null;
  style?: NodeStyleModel;
  metadata?: NodeMetadataModel;
  position: Position | null;
  layoutMode: "automatic" | "manual";
}

export interface ChildEdge {
  id: string;
  type: "child";
  source: string;
  target: string;
  order: number;
}

export interface CrossLinkEdge {
  id: string;
  type: "cross-link";
  source: string;
  target: string;
  label?: string;
}

export type MapEdge = ChildEdge | CrossLinkEdge;

export interface MapDocumentModel {
  format: "essaymap";
  version: 1;
  rootNodeId: string;
  detachedRootIds: string[];
  nodes: MapNode[];
  edges: MapEdge[];
  view: {
    zoom: number;
    viewport: Position;
    collapsedNodeIds: string[];
  };
}

export interface ClipboardBranchModel {
  rootId: string;
  nodes: MapNode[];
  edges: MapEdge[];
}

export interface OutlineItem {
  nodeId: string;
  parentId: string | null;
  text: string;
  /** 1-based ARIA tree level (root = 1, direct children = 2, ...). */
  level: number;
  siblingPosition: number;
  siblingCount: number;
  isDetached: boolean;
  hasNotes: boolean;
  hasChildren: boolean;
  isCollapsed: boolean;
  hiddenDescendantCount: number;
  iconLabel?: string;
}

export interface RadialPositionedNode {
  node: MapNode;
  x: number;
  y: number;
  width: number;
  height: number;
  bounds: NodeBounds;
  side: "root" | "left" | "right" | "detached";
  isDetached: boolean;
  hiddenDescendantCount: number;
}

export interface NodeBounds {
  x: number;
  y: number;
  width: number;
  height: number;
}

const NODE_MIN_WIDTH = 140;
const NODE_MAX_WIDTH = 340;
const NODE_HEIGHT = 48;
const CHAR_WIDTH = 9;
const HORIZONTAL_GAP = 72;
const VERTICAL_GAP = 28;
const DETACHED_GAP = 96;
const COLLISION_PADDING = 12;

export function sanitiseDocumentForSerialization(doc: MapDocumentModel): MapDocumentModel {
  return {
    ...doc,
    nodes: doc.nodes.map((node) => {
      if (!node.attachments || node.attachments.length === 0) {
        return node;
      }
      return {
        ...node,
        attachments: node.attachments.map(({ previewUrl: _ignored, ...canonical }) => canonical),
      };
    }),
  };
}

function measureNodeBox(node: MapNode, textScale = 1): { width: number; height: number } {
  const scale = Math.max(1, textScale);
  const fontFactor = node.style?.fontSize ? Math.max(1, node.style.fontSize / 16) : 1;
  const effectiveScale = scale * fontFactor;
  const extraWidth = (node.icon ? 24 : 0) + 40;
  const rawWidth = node.text.length * CHAR_WIDTH * effectiveScale + extraWidth;
  const maxWidth = NODE_MAX_WIDTH * scale;
  const width = Math.max(NODE_MIN_WIDTH * scale, Math.min(maxWidth, rawWidth));
  const lines = Math.max(1, Math.ceil(rawWidth / maxWidth));
  const height = Math.max(NODE_HEIGHT * effectiveScale, lines * 24 * effectiveScale + 24);
  return { width, height };
}

function boundsFromCenter(cx: number, cy: number, width: number, height: number): NodeBounds {
  return { x: cx - width / 2, y: cy - height / 2, width, height };
}

function boundsIntersect(a: NodeBounds, b: NodeBounds, padding: number): boolean {
  return (
    a.x - padding < b.x + b.width &&
    a.x + a.width + padding > b.x &&
    a.y - padding < b.y + b.height &&
    a.y + a.height + padding > b.y
  );
}

let nextLocalCounter = 1;

function nextId(prefix: string): string {
  nextLocalCounter += 1;
  return `${prefix}_${nextLocalCounter}`;
}

function findParentEdge(doc: MapDocumentModel, nodeId: string): ChildEdge | undefined {
  return doc.edges.find((e): e is ChildEdge => e.type === "child" && e.target === nodeId);
}

function reindexParent(edges: MapEdge[], parentId: string): MapEdge[] {
  const siblings = edges
    .filter((e): e is ChildEdge => e.type === "child" && e.source === parentId)
    .sort((a, b) => a.order - b.order || a.id.localeCompare(b.id));
  const orderById = new Map<string, number>();
  siblings.forEach((edge, idx) => orderById.set(edge.id, idx));

  return edges.map((edge) => {
    if (edge.type === "child" && orderById.has(edge.id)) {
      return { ...edge, order: orderById.get(edge.id)! };
    }
    return edge;
  });
}

export function collectSubtreeIds(doc: MapDocumentModel, rootId: string): Set<string> {
  const childrenByParent = new Map<string, string[]>();
  for (const edge of doc.edges) {
    if (edge.type === "child") {
      const list = childrenByParent.get(edge.source) ?? [];
      list.push(edge.target);
      childrenByParent.set(edge.source, list);
    }
  }
  const visited = new Set<string>();
  const stack = [rootId];
  while (stack.length > 0) {
    const curr = stack.pop()!;
    if (visited.has(curr)) {
      continue;
    }
    visited.add(curr);
    const children = childrenByParent.get(curr) ?? [];
    for (const child of children) {
      stack.push(child);
    }
  }
  return visited;
}

export function getDetachedNodeIds(doc: MapDocumentModel): Set<string> {
  const detached = new Set<string>();
  for (const detRoot of doc.detachedRootIds) {
    for (const id of collectSubtreeIds(doc, detRoot)) {
      detached.add(id);
    }
  }
  return detached;
}

export function descendantCount(doc: MapDocumentModel, nodeId: string): number {
  return Math.max(0, collectSubtreeIds(doc, nodeId).size - 1);
}

export function createInitialEssayMap(rootTitle = "Untitled essay"): MapDocumentModel {
  return {
    format: "essaymap",
    version: 1,
    rootNodeId: "n_root",
    detachedRootIds: [],
    nodes: [
      {
        id: "n_root",
        text: rootTitle,
        position: null,
        layoutMode: "automatic",
      },
    ],
    edges: [],
    view: {
      zoom: 1.0,
      viewport: { x: 0, y: 0 },
      collapsedNodeIds: [],
    },
  };
}

export function addChildNode(
  doc: MapDocumentModel,
  parentId: string,
  text: string,
): { doc: MapDocumentModel; newNodeId: string } {
  const existingChildren = doc.edges.filter(
    (e): e is ChildEdge => e.type === "child" && e.source === parentId,
  );
  const newNodeId = nextId("n");
  const newEdgeId = nextId("e");

  const nextDoc: MapDocumentModel = {
    ...doc,
    nodes: [
      ...doc.nodes,
      {
        id: newNodeId,
        text,
        position: null,
        layoutMode: "automatic",
      },
    ],
    edges: [
      ...doc.edges,
      {
        id: newEdgeId,
        type: "child",
        source: parentId,
        target: newNodeId,
        order: existingChildren.length,
      },
    ],
  };

  return { doc: nextDoc, newNodeId };
}

export function addSiblingNode(
  doc: MapDocumentModel,
  targetId: string,
  text: string,
): { doc: MapDocumentModel; newNodeId: string } | null {
  if (targetId === doc.rootNodeId) {
    return null;
  }

  const incoming = findParentEdge(doc, targetId);
  if (!incoming) {
    return null;
  }

  const insertOrder = incoming.order + 1;
  const newNodeId = nextId("n");
  const newEdgeId = nextId("e");

  const updatedEdges: MapEdge[] = doc.edges.map((edge) => {
    if (edge.type === "child" && edge.source === incoming.source && edge.order >= insertOrder) {
      return { ...edge, order: edge.order + 1 };
    }
    return edge;
  });

  updatedEdges.push({
    id: newEdgeId,
    type: "child",
    source: incoming.source,
    target: newNodeId,
    order: insertOrder,
  });

  return {
    doc: {
      ...doc,
      nodes: [
        ...doc.nodes,
        {
          id: newNodeId,
          text,
          position: null,
          layoutMode: "automatic",
        },
      ],
      edges: updatedEdges,
    },
    newNodeId,
  };
}

export function editNodeText(
  doc: MapDocumentModel,
  nodeId: string,
  newText: string,
): MapDocumentModel {
  return {
    ...doc,
    nodes: doc.nodes.map((node) => (node.id === nodeId ? { ...node, text: newText } : node)),
  };
}

export function editNodeNote(
  doc: MapDocumentModel,
  nodeId: string,
  note: string,
): MapDocumentModel {
  return editNodeNoteRichText(doc, nodeId, note, {});
}

export function editNodeNoteRichText(
  doc: MapDocumentModel,
  nodeId: string,
  note: string,
  format: { bold?: boolean; italic?: boolean; underline?: boolean },
): MapDocumentModel {
  return {
    ...doc,
    nodes: doc.nodes.map((node) => {
      if (node.id !== nodeId) {
        return node;
      }
      const existingFormat = node.noteRichText?.[0];
      const bold = format.bold ?? existingFormat?.bold;
      const italic = format.italic ?? existingFormat?.italic;
      const underline = format.underline ?? existingFormat?.underline;
      const span: RichTextSpanModel = {
        text: note,
        ...(bold ? { bold: true } : {}),
        ...(italic ? { italic: true } : {}),
        ...(underline ? { underline: true } : {}),
      };
      return {
        ...node,
        note: note.length > 0 ? note : undefined,
        noteRichText: note.length > 0 ? [span] : undefined,
      };
    }),
  };
}

export function addNodeLink(
  doc: MapDocumentModel,
  nodeId: string,
  url: string,
  label?: string,
): MapDocumentModel {
  const trimmedLabel = label?.trim();
  const nextLink: NodeLinkModel = {
    url: url.trim(),
    ...(trimmedLabel ? { label: trimmedLabel } : {}),
  };
  return {
    ...doc,
    nodes: doc.nodes.map((node) =>
      node.id === nodeId ? { ...node, links: [...(node.links ?? []), nextLink] } : node,
    ),
  };
}

export function removeNodeLink(
  doc: MapDocumentModel,
  nodeId: string,
  linkIndex: number,
): MapDocumentModel {
  return {
    ...doc,
    nodes: doc.nodes.map((node) =>
      node.id === nodeId
        ? { ...node, links: (node.links ?? []).filter((_, idx) => idx !== linkIndex) }
        : node,
    ),
  };
}

export function updateNodeStyle(
  doc: MapDocumentModel,
  nodeId: string,
  patch: Partial<NodeStyleModel>,
): MapDocumentModel {
  return {
    ...doc,
    nodes: doc.nodes.map((node) =>
      node.id === nodeId ? { ...node, style: { ...(node.style ?? {}), ...patch } } : node,
    ),
  };
}

export function setNodeIcon(
  doc: MapDocumentModel,
  nodeId: string,
  icon: string | null,
): MapDocumentModel {
  return {
    ...doc,
    nodes: doc.nodes.map((node) => (node.id === nodeId ? { ...node, icon } : node)),
  };
}

export function addNodeTag(
  doc: MapDocumentModel,
  nodeId: string,
  rawTag: string,
): MapDocumentModel | null {
  const trimmed = rawTag.trim();
  if (!trimmed) {
    return null;
  }
  const target = doc.nodes.find((n) => n.id === nodeId);
  if (!target) {
    return null;
  }
  const existing = target.metadata?.tags ?? [];
  if (existing.some((tag) => tag.toLowerCase() === trimmed.toLowerCase())) {
    return null;
  }
  return {
    ...doc,
    nodes: doc.nodes.map((node) =>
      node.id === nodeId
        ? {
            ...node,
            metadata: {
              ...(node.metadata ?? {}),
              tags: [...existing, trimmed],
            },
          }
        : node,
    ),
  };
}

export function removeNodeTag(
  doc: MapDocumentModel,
  nodeId: string,
  tagToRemove: string,
): MapDocumentModel {
  return {
    ...doc,
    nodes: doc.nodes.map((node) => {
      if (node.id !== nodeId) {
        return node;
      }
      const nextTags = (node.metadata?.tags ?? []).filter(
        (tag) => tag.toLowerCase() !== tagToRemove.toLowerCase(),
      );
      return {
        ...node,
        metadata: {
          ...(node.metadata ?? {}),
          tags: nextTags,
        },
      };
    }),
  };
}

export function addNodeAttachment(
  doc: MapDocumentModel,
  nodeId: string,
  attachment: NodeAttachmentModel,
): MapDocumentModel {
  return {
    ...doc,
    nodes: doc.nodes.map((node) =>
      node.id === nodeId
        ? { ...node, attachments: [...(node.attachments ?? []), attachment] }
        : node,
    ),
  };
}

export function removeNodeAttachment(
  doc: MapDocumentModel,
  nodeId: string,
  attachmentId: string,
): MapDocumentModel {
  return {
    ...doc,
    nodes: doc.nodes.map((node) =>
      node.id === nodeId
        ? {
            ...node,
            attachments: (node.attachments ?? []).filter((att) => att.id !== attachmentId),
          }
        : node,
    ),
  };
}

export function reorderSibling(
  doc: MapDocumentModel,
  nodeId: string,
  delta: -1 | 1,
): MapDocumentModel | null {
  const incoming = findParentEdge(doc, nodeId);
  if (!incoming) {
    return null;
  }
  const siblings = doc.edges
    .filter((e): e is ChildEdge => e.type === "child" && e.source === incoming.source)
    .sort((a, b) => a.order - b.order);

  const currIndex = siblings.findIndex((e) => e.target === nodeId);
  const nextIndex = currIndex + delta;
  if (currIndex < 0 || nextIndex < 0 || nextIndex >= siblings.length) {
    return null;
  }

  const reordered = [...siblings];
  const [moving] = reordered.splice(currIndex, 1);
  reordered.splice(nextIndex, 0, moving);
  const orderMap = new Map<string, number>();
  reordered.forEach((e, idx) => orderMap.set(e.id, idx));

  return {
    ...doc,
    edges: doc.edges.map((edge) =>
      edge.type === "child" && orderMap.has(edge.id)
        ? { ...edge, order: orderMap.get(edge.id)! }
        : edge,
    ),
  };
}

export function moveBranch(
  doc: MapDocumentModel,
  nodeId: string,
  newParentId: string,
  newOrder: number,
): MapDocumentModel | null {
  if (nodeId === doc.rootNodeId) {
    return null;
  }
  if (collectSubtreeIds(doc, nodeId).has(newParentId)) {
    return null;
  }

  const oldParent = findParentEdge(doc, nodeId)?.source;
  let edges = doc.edges.filter((e) => !(e.type === "child" && e.target === nodeId));
  if (oldParent) {
    edges = reindexParent(edges, oldParent);
  }

  const existingCount = edges.filter(
    (e): e is ChildEdge => e.type === "child" && e.source === newParentId,
  ).length;
  const insertAt = Math.max(0, Math.min(newOrder, existingCount));

  edges = edges.map((e) => {
    if (e.type === "child" && e.source === newParentId && e.order >= insertAt) {
      return { ...e, order: e.order + 1 };
    }
    return e;
  });

  edges.push({
    id: nextId("e"),
    type: "child",
    source: newParentId,
    target: nodeId,
    order: insertAt,
  });

  return {
    ...doc,
    detachedRootIds: doc.detachedRootIds.filter((id) => id !== nodeId),
    edges,
  };
}

export function promoteNode(doc: MapDocumentModel, nodeId: string): MapDocumentModel | null {
  const parentEdge = findParentEdge(doc, nodeId);
  if (!parentEdge) {
    return null;
  }
  const grandparentEdge = findParentEdge(doc, parentEdge.source);
  if (!grandparentEdge) {
    return null;
  }
  return moveBranch(doc, nodeId, grandparentEdge.source, grandparentEdge.order + 1);
}

export function demoteNode(doc: MapDocumentModel, nodeId: string): MapDocumentModel | null {
  const parentEdge = findParentEdge(doc, nodeId);
  if (!parentEdge || parentEdge.order === 0) {
    return null;
  }
  const prevSibling = doc.edges.find(
    (e): e is ChildEdge =>
      e.type === "child" && e.source === parentEdge.source && e.order === parentEdge.order - 1,
  );
  if (!prevSibling) {
    return null;
  }
  const prevChildCount = doc.edges.filter(
    (e): e is ChildEdge => e.type === "child" && e.source === prevSibling.target,
  ).length;
  return moveBranch(doc, nodeId, prevSibling.target, prevChildCount);
}

export function deleteSubtree(doc: MapDocumentModel, nodeId: string): MapDocumentModel | null {
  if (nodeId === doc.rootNodeId) {
    return null;
  }
  const oldParent = findParentEdge(doc, nodeId)?.source;
  const toRemove = collectSubtreeIds(doc, nodeId);

  let edges = doc.edges.filter((e) => !toRemove.has(e.source) && !toRemove.has(e.target));
  if (oldParent) {
    edges = reindexParent(edges, oldParent);
  }

  return {
    ...doc,
    nodes: doc.nodes.filter((n) => !toRemove.has(n.id)),
    detachedRootIds: doc.detachedRootIds.filter((id) => !toRemove.has(id)),
    edges,
    view: {
      ...doc.view,
      collapsedNodeIds: doc.view.collapsedNodeIds.filter((id) => !toRemove.has(id)),
    },
  };
}

export function deleteNodeOnly(doc: MapDocumentModel, nodeId: string): MapDocumentModel | null {
  if (nodeId === doc.rootNodeId) {
    return null;
  }

  const directChildren = doc.edges
    .filter((e): e is ChildEdge => e.type === "child" && e.source === nodeId)
    .sort((a, b) => a.order - b.order)
    .map((e) => e.target);

  const detIdx = doc.detachedRootIds.indexOf(nodeId);
  if (detIdx >= 0) {
    const nextDetached = [...doc.detachedRootIds];
    nextDetached.splice(detIdx, 1, ...directChildren);
    return {
      ...doc,
      nodes: doc.nodes.filter((n) => n.id !== nodeId),
      detachedRootIds: nextDetached,
      edges: doc.edges.filter((e) => e.source !== nodeId && e.target !== nodeId),
      view: {
        ...doc.view,
        collapsedNodeIds: doc.view.collapsedNodeIds.filter((id) => id !== nodeId),
      },
    };
  }

  const parentEdge = findParentEdge(doc, nodeId);
  if (!parentEdge) {
    return null;
  }

  let edges = doc.edges.filter((e) => e.source !== nodeId && e.target !== nodeId);
  const shift = directChildren.length;
  edges = edges.map((e) => {
    if (e.type === "child" && e.source === parentEdge.source && e.order > parentEdge.order) {
      return { ...e, order: e.order - 1 + shift };
    }
    return e;
  });

  directChildren.forEach((childId, offset) => {
    edges.push({
      id: nextId("e"),
      type: "child",
      source: parentEdge.source,
      target: childId,
      order: parentEdge.order + offset,
    });
  });
  edges = reindexParent(edges, parentEdge.source);

  return {
    ...doc,
    nodes: doc.nodes.filter((n) => n.id !== nodeId),
    edges,
    view: {
      ...doc.view,
      collapsedNodeIds: doc.view.collapsedNodeIds.filter((id) => id !== nodeId),
    },
  };
}

export function disconnectBranch(doc: MapDocumentModel, nodeId: string): MapDocumentModel | null {
  if (nodeId === doc.rootNodeId) {
    return null;
  }
  if (doc.detachedRootIds.includes(nodeId)) {
    return doc;
  }
  const oldParent = findParentEdge(doc, nodeId)?.source;
  let edges = doc.edges.filter((e) => !(e.type === "child" && e.target === nodeId));
  if (oldParent) {
    edges = reindexParent(edges, oldParent);
  }
  return {
    ...doc,
    detachedRootIds: [...doc.detachedRootIds, nodeId],
    edges,
  };
}

export function reconnectBranch(
  doc: MapDocumentModel,
  detachedRootId: string,
  targetParentId: string,
): MapDocumentModel | null {
  if (!doc.detachedRootIds.includes(detachedRootId)) {
    return null;
  }
  const existingChildren = doc.edges.filter(
    (e): e is ChildEdge => e.type === "child" && e.source === targetParentId,
  ).length;
  return moveBranch(doc, detachedRootId, targetParentId, existingChildren);
}

export function addCrossLink(
  doc: MapDocumentModel,
  sourceId: string,
  targetId: string,
  label?: string,
): MapDocumentModel | null {
  if (sourceId === targetId) {
    return null;
  }
  const trimmed = label?.trim();
  const edge: CrossLinkEdge = {
    id: nextId("xl"),
    type: "cross-link",
    source: sourceId,
    target: targetId,
    ...(trimmed ? { label: trimmed } : {}),
  };
  return {
    ...doc,
    edges: [...doc.edges, edge],
  };
}

export function deleteCrossLink(doc: MapDocumentModel, edgeId: string): MapDocumentModel {
  return {
    ...doc,
    edges: doc.edges.filter((e) => !(e.type === "cross-link" && e.id === edgeId)),
  };
}

export function copyBranch(doc: MapDocumentModel, nodeId: string): ClipboardBranchModel | null {
  const subtree = collectSubtreeIds(doc, nodeId);
  if (subtree.size === 0) {
    return null;
  }
  const nodes = doc.nodes.filter((n) => subtree.has(n.id)).map((n) => ({ ...n }));
  const edges = doc.edges
    .filter((e) => subtree.has(e.source) && subtree.has(e.target))
    .map((e) => ({ ...e }));

  return { rootId: nodeId, nodes, edges };
}

export function pasteBranch(
  doc: MapDocumentModel,
  clipboard: ClipboardBranchModel,
  targetParentId: string,
): { doc: MapDocumentModel; newNodeId: string } | null {
  const idMap = new Map<string, string>();
  for (const node of clipboard.nodes) {
    idMap.set(node.id, nextId("n"));
  }
  const newRootId = idMap.get(clipboard.rootId);
  if (!newRootId) {
    return null;
  }

  const clonedNodes: MapNode[] = clipboard.nodes.map((node) => ({
    ...node,
    id: idMap.get(node.id)!,
  }));

  const clonedEdges: MapEdge[] = clipboard.edges.map((edge) =>
    edge.type === "child"
      ? {
          id: nextId("e"),
          type: "child",
          source: idMap.get(edge.source)!,
          target: idMap.get(edge.target)!,
          order: edge.order,
        }
      : {
          id: nextId("xl"),
          type: "cross-link",
          source: idMap.get(edge.source)!,
          target: idMap.get(edge.target)!,
          ...(edge.label ? { label: edge.label } : {}),
        },
  );

  const existingCount = doc.edges.filter(
    (e): e is ChildEdge => e.type === "child" && e.source === targetParentId,
  ).length;

  const attachEdge: ChildEdge = {
    id: nextId("e"),
    type: "child",
    source: targetParentId,
    target: newRootId,
    order: existingCount,
  };

  return {
    doc: {
      ...doc,
      nodes: [...doc.nodes, ...clonedNodes],
      edges: [...doc.edges, ...clonedEdges, attachEdge],
    },
    newNodeId: newRootId,
  };
}

function walkOutlineTree(
  doc: MapDocumentModel,
  rootIds: string[],
  isDetached: boolean,
  respectCollapsed = true,
): OutlineItem[] {
  const nodesById = new Map<string, MapNode>(doc.nodes.map((n) => [n.id, n]));
  const childrenByParent = new Map<string, ChildEdge[]>();
  const collapsedSet = new Set(respectCollapsed ? doc.view.collapsedNodeIds : []);

  for (const edge of doc.edges) {
    if (edge.type !== "child") {
      continue;
    }
    const list = childrenByParent.get(edge.source) ?? [];
    list.push(edge);
    childrenByParent.set(edge.source, list);
  }

  for (const list of childrenByParent.values()) {
    list.sort((a, b) => a.order - b.order || a.target.localeCompare(b.target));
  }

  const items: OutlineItem[] = [];
  const visited = new Set<string>();

  function walk(
    nodeId: string,
    parentId: string | null,
    ariaLevel: number,
    siblingPosition: number,
    siblingCount: number,
  ) {
    if (visited.has(nodeId)) {
      return;
    }
    const node = nodesById.get(nodeId);
    if (!node) {
      return;
    }
    visited.add(nodeId);

    const children = childrenByParent.get(nodeId) ?? [];
    const hasChildren = children.length > 0;
    const isCollapsed = hasChildren && collapsedSet.has(nodeId);
    const hiddenDescendantCount = isCollapsed ? descendantCount(doc, nodeId) : 0;

    items.push({
      nodeId: node.id,
      parentId,
      text: node.text,
      level: ariaLevel,
      siblingPosition,
      siblingCount,
      isDetached,
      hasNotes: Boolean(node.note && node.note.trim().length > 0),
      hasChildren,
      isCollapsed,
      hiddenDescendantCount,
      iconLabel: getCuratedIcon(node.icon)?.label,
    });

    if (isCollapsed) {
      return;
    }

    children.forEach((edge, idx) => {
      walk(edge.target, node.id, ariaLevel + 1, idx + 1, children.length);
    });
  }

  rootIds.forEach((rootId, idx) => {
    walk(rootId, null, 1, idx + 1, rootIds.length);
  });

  return items;
}

export function projectMainOutline(
  doc: MapDocumentModel,
  respectCollapsed = true,
): OutlineItem[] {
  return walkOutlineTree(doc, [doc.rootNodeId], false, respectCollapsed);
}

export function projectDetachedOutline(
  doc: MapDocumentModel,
  respectCollapsed = true,
): OutlineItem[] {
  return walkOutlineTree(doc, doc.detachedRootIds, true, respectCollapsed);
}

export function projectOutline(doc: MapDocumentModel): OutlineItem[] {
  return [...projectMainOutline(doc, false), ...projectDetachedOutline(doc, false)];
}

/**
 * Balanced radial layout relative to primary root origin (0, 0).
 * Respects collapsed branches and detached branches with zero automatic overlaps.
 */
export function computeRadialLayout(
  doc: MapDocumentModel,
  respectCollapsed = true,
  textScale = 1,
): RadialPositionedNode[] {
  const scale = Math.max(1, textScale);
  const hGap = HORIZONTAL_GAP * scale;
  const vGap = VERTICAL_GAP * scale;
  const detGap = DETACHED_GAP * scale;
  const nodesById = new Map<string, MapNode>(doc.nodes.map((n) => [n.id, n]));
  const childrenByParent = new Map<string, ChildEdge[]>();

  for (const edge of doc.edges) {
    if (edge.type === "child") {
      const list = childrenByParent.get(edge.source) ?? [];
      list.push(edge);
      childrenByParent.set(edge.source, list);
    }
  }
  for (const list of childrenByParent.values()) {
    list.sort((a, b) => a.order - b.order || a.target.localeCompare(b.target));
  }

  const collapsedSet = new Set(respectCollapsed ? doc.view.collapsedNodeIds : []);
  const sizeById = new Map<string, { width: number; height: number }>();
  for (const node of doc.nodes) {
    sizeById.set(node.id, measureNodeBox(node, scale));
  }

  const heightMemo = new Map<string, number>();
  const computeSubtreeHeight = (nodeId: string, seen = new Set<string>()): number => {
    const cached = heightMemo.get(nodeId);
    if (cached !== undefined) {
      return cached;
    }
    const ownH = sizeById.get(nodeId)?.height ?? NODE_HEIGHT * scale;
    if (collapsedSet.has(nodeId) || seen.has(nodeId)) {
      heightMemo.set(nodeId, ownH);
      return ownH;
    }
    seen.add(nodeId);
    const kids = childrenByParent.get(nodeId) ?? [];
    let total = ownH;
    if (kids.length > 0) {
      let sum = 0;
      for (const edge of kids) {
        sum += computeSubtreeHeight(edge.target, seen);
      }
      sum += vGap * (kids.length - 1);
      total = Math.max(ownH, sum);
    }
    seen.delete(nodeId);
    heightMemo.set(nodeId, total);
    return total;
  };

  const positioned: RadialPositionedNode[] = [];
  const placed = new Set<string>();

  const placeBranch = (
    nodeId: string,
    parentOuterX: number | null,
    bandTop: number,
    side: "left" | "right" | "detached",
    isDetached: boolean,
  ) => {
    if (placed.has(nodeId)) {
      return;
    }
    const node = nodesById.get(nodeId);
    if (!node) {
      return;
    }
    placed.add(nodeId);

    const { width, height } = sizeById.get(nodeId) ?? {
      width: NODE_MIN_WIDTH * scale,
      height: NODE_HEIGHT * scale,
    };
    const bandH = heightMemo.get(nodeId) ?? height;
    const dir = side === "left" ? -1 : 1;

    const autoX = parentOuterX === null ? 0 : parentOuterX + dir * (hGap + width / 2);
    const autoY = bandTop + bandH / 2;

    const isManual = node.layoutMode === "manual" && node.position !== null;
    const x = isManual && node.position ? node.position.x : autoX;
    const y = isManual && node.position ? node.position.y : autoY;

    const isCollapsed = collapsedSet.has(nodeId);
    const hiddenDescendantCount = isCollapsed ? descendantCount(doc, nodeId) : 0;

    positioned.push({
      node,
      x,
      y,
      width,
      height,
      bounds: boundsFromCenter(x, y, width, height),
      side,
      isDetached,
      hiddenDescendantCount,
    });

    if (isCollapsed) {
      return;
    }

    const kids = childrenByParent.get(nodeId) ?? [];
    if (kids.length === 0) {
      return;
    }

    let kidsTotalH = 0;
    for (const edge of kids) {
      kidsTotalH += heightMemo.get(edge.target) ?? NODE_HEIGHT * scale;
    }
    kidsTotalH += vGap * (kids.length - 1);

    let cursorY = y - kidsTotalH / 2;
    const myOuterX = x + dir * (width / 2);
    for (const edge of kids) {
      const ch = heightMemo.get(edge.target) ?? NODE_HEIGHT * scale;
      placeBranch(edge.target, myOuterX, cursorY, side, isDetached);
      cursorY += ch + vGap;
    }
  };

  const root = nodesById.get(doc.rootNodeId);
  if (root) {
    const { width: rootW, height: rootH } = sizeById.get(root.id) ?? {
      width: NODE_MIN_WIDTH * scale,
      height: NODE_HEIGHT * scale,
    };
    const isManualRoot = root.layoutMode === "manual" && root.position !== null;
    const rootX = isManualRoot && root.position ? root.position.x : 0;
    const rootY = isManualRoot && root.position ? root.position.y : 0;
    const rootCollapsed = collapsedSet.has(root.id);

    placed.add(root.id);
    positioned.push({
      node: root,
      x: rootX,
      y: rootY,
      width: rootW,
      height: rootH,
      bounds: boundsFromCenter(rootX, rootY, rootW, rootH),
      side: "root",
      isDetached: false,
      hiddenDescendantCount: rootCollapsed ? descendantCount(doc, root.id) : 0,
    });

    if (!rootCollapsed) {
      const level1 = childrenByParent.get(root.id) ?? [];
      for (const edge of level1) {
        computeSubtreeHeight(edge.target);
      }

      const rightBranches: ChildEdge[] = [];
      const leftBranches: ChildEdge[] = [];
      let rightH = 0;
      let leftH = 0;

      for (const edge of level1) {
        const ch = heightMemo.get(edge.target) ?? NODE_HEIGHT * scale;
        if (rightH <= leftH) {
          if (rightBranches.length > 0) {
            rightH += vGap;
          }
          rightH += ch;
          rightBranches.push(edge);
        } else {
          if (leftBranches.length > 0) {
            leftH += vGap;
          }
          leftH += ch;
          leftBranches.push(edge);
        }
      }

      let rCursor = rootY - rightH / 2;
      for (const edge of rightBranches) {
        const bh = heightMemo.get(edge.target) ?? NODE_HEIGHT * scale;
        placeBranch(edge.target, rootX + rootW / 2, rCursor, "right", false);
        rCursor += bh + vGap;
      }

      let lCursor = rootY - leftH / 2;
      for (const edge of leftBranches) {
        const bh = heightMemo.get(edge.target) ?? NODE_HEIGHT * scale;
        placeBranch(edge.target, rootX - rootW / 2, lCursor, "left", false);
        lCursor += bh + vGap;
      }
    }
  }

  if (doc.detachedRootIds.length > 0) {
    for (const detRoot of doc.detachedRootIds) {
      computeSubtreeHeight(detRoot);
    }
    const mainBottom = positioned.reduce((maxY, item) => Math.max(maxY, item.y + item.height / 2), 0);
    let detCursorY = mainBottom + detGap;
    for (const detRoot of doc.detachedRootIds) {
      const dh = heightMemo.get(detRoot) ?? NODE_HEIGHT * scale;
      placeBranch(detRoot, null, detCursorY, "detached", true);
      detCursorY += dh + vGap * 2;
    }
  }

  return positioned;
}

export function moveNodeSubtree(
  doc: MapDocumentModel,
  nodeId: string,
  dx: number,
  dy: number,
  textScale = 1,
): MapDocumentModel {
  const fullLayout = computeRadialLayout(doc, false, textScale);
  const posById = new Map<string, Position>(fullLayout.map((p) => [p.node.id, { x: p.x, y: p.y }]));
  const subtree = collectSubtreeIds(doc, nodeId);

  return {
    ...doc,
    nodes: doc.nodes.map((node) => {
      if (!subtree.has(node.id)) {
        return node;
      }
      const cur = posById.get(node.id) ?? { x: 0, y: 0 };
      return {
        ...node,
        layoutMode: "manual",
        position: { x: cur.x + dx, y: cur.y + dy },
      };
    }),
  };
}

export function resolveManualCollisions(doc: MapDocumentModel, textScale = 1): MapDocumentModel {
  const manualSet = new Set(
    doc.nodes
      .filter((n) => n.layoutMode === "manual" && n.position !== null)
      .map((n) => n.id),
  );
  if (manualSet.size === 0) {
    return doc;
  }

  const parentMap = new Map<string, string>();
  for (const edge of doc.edges) {
    if (edge.type === "child") {
      parentMap.set(edge.target, edge.source);
    }
  }

  const manualRoots = doc.nodes
    .filter((n) => {
      if (!manualSet.has(n.id)) {
        return false;
      }
      let cursor = parentMap.get(n.id);
      const seen = new Set<string>();
      while (cursor && !seen.has(cursor)) {
        seen.add(cursor);
        if (manualSet.has(cursor)) {
          return false;
        }
        cursor = parentMap.get(cursor);
      }
      return true;
    })
    .map((n) => n.id);

  let working = doc;
  const subtrees = new Map<string, Set<string>>(
    manualRoots.map((root) => [root, collectSubtreeIds(working, root)]),
  );

  for (let iter = 0; iter < 48; iter += 1) {
    const layout = computeRadialLayout(working, true, textScale);
    let moved = false;

    for (const mRoot of manualRoots) {
      const sub = subtrees.get(mRoot)!;
      let delta: { dx: number; dy: number } | null = null;

      outer: for (const a of layout) {
        if (!sub.has(a.node.id)) {
          continue;
        }
        const aBox = a.bounds;
        for (const b of layout) {
          if (sub.has(b.node.id)) {
            continue;
          }
          const bBox = b.bounds;
          if (boundsIntersect(aBox, bBox, COLLISION_PADDING)) {
            const pad = COLLISION_PADDING + 4;
            const candidates = [
              { dx: 0, dy: bBox.y + bBox.height + pad - aBox.y },
              { dx: 0, dy: -(aBox.y + aBox.height + pad - bBox.y) },
              { dx: bBox.x + bBox.width + pad - aBox.x, dy: 0 },
              { dx: -(aBox.x + aBox.width + pad - bBox.x), dy: 0 },
            ];
            candidates.sort((c1, c2) => Math.abs(c1.dx) + Math.abs(c1.dy) - (Math.abs(c2.dx) + Math.abs(c2.dy)));
            delta = candidates[0];
            break outer;
          }
        }
      }

      if (delta && (Math.abs(delta.dx) > 1e-6 || Math.abs(delta.dy) > 1e-6)) {
        working = moveNodeSubtree(working, mRoot, delta.dx, delta.dy, textScale);
        moved = true;
        break;
      }
    }

    if (!moved) {
      break;
    }
  }

  return working;
}

export function reapplyAutomaticLayout(doc: MapDocumentModel): MapDocumentModel {
  return {
    ...doc,
    nodes: doc.nodes.map((node) => ({
      ...node,
      position: null,
      layoutMode: "automatic",
    })),
  };
}

export function setNodeCollapsed(
  doc: MapDocumentModel,
  nodeId: string,
  collapsed: boolean,
): MapDocumentModel {
  const existing = doc.view.collapsedNodeIds;
  const already = existing.includes(nodeId);
  if (collapsed && already) {
    return doc;
  }
  if (!collapsed && !already) {
    return doc;
  }
  return {
    ...doc,
    view: {
      ...doc.view,
      collapsedNodeIds: collapsed
        ? [...existing, nodeId]
        : existing.filter((id) => id !== nodeId),
    },
  };
}

export function computeFitViewport(
  positioned: RadialPositionedNode[],
  viewportWidth: number,
  viewportHeight: number,
  padding = 32,
): { zoom: number; viewport: Position } {
  if (positioned.length === 0) {
    return { zoom: 1, viewport: { x: 0, y: 0 } };
  }
  let minX = Number.POSITIVE_INFINITY;
  let maxX = Number.NEGATIVE_INFINITY;
  let minY = Number.POSITIVE_INFINITY;
  let maxY = Number.NEGATIVE_INFINITY;
  for (const item of positioned) {
    minX = Math.min(minX, item.x - item.width / 2);
    maxX = Math.max(maxX, item.x + item.width / 2);
    minY = Math.min(minY, item.y - item.height / 2);
    maxY = Math.max(maxY, item.y + item.height / 2);
  }
  const contentW = Math.max(1, maxX - minX);
  const contentH = Math.max(1, maxY - minY);
  const availW = Math.max(1, viewportWidth - padding * 2);
  const availH = Math.max(1, viewportHeight - padding * 2);
  const rawZoom = Math.min(availW / contentW, availH / contentH);
  const zoom = Math.max(0.1, Math.min(5.0, Math.round(rawZoom * 100) / 100));
  const midX = (minX + maxX) / 2;
  const midY = (minY + maxY) / 2;
  return {
    zoom,
    viewport: { x: -midX, y: -midY },
  };
}
