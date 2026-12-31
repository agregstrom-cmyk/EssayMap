export interface Position {
  x: number;
  y: number;
}

export interface MapNode {
  id: string;
  text: string;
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
  text: string;
  /** 1-based ARIA tree level (root = 1, direct children = 2, ...). */
  level: number;
  siblingPosition: number;
  siblingCount: number;
  isDetached: boolean;
}

export interface RadialPositionedNode {
  node: MapNode;
  x: number;
  y: number;
  side: "root" | "left" | "right" | "detached";
  isDetached: boolean;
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
): OutlineItem[] {
  const nodesById = new Map<string, MapNode>(doc.nodes.map((n) => [n.id, n]));
  const childrenByParent = new Map<string, ChildEdge[]>();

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

    items.push({
      nodeId: node.id,
      text: node.text,
      level: ariaLevel,
      siblingPosition,
      siblingCount,
      isDetached,
    });

    const children = childrenByParent.get(nodeId) ?? [];
    children.forEach((edge, idx) => {
      walk(edge.target, ariaLevel + 1, idx + 1, children.length);
    });
  }

  rootIds.forEach((rootId, idx) => {
    walk(rootId, 1, idx + 1, rootIds.length);
  });

  return items;
}

export function projectMainOutline(doc: MapDocumentModel): OutlineItem[] {
  return walkOutlineTree(doc, [doc.rootNodeId], false);
}

export function projectDetachedOutline(doc: MapDocumentModel): OutlineItem[] {
  return walkOutlineTree(doc, doc.detachedRootIds, true);
}

export function projectOutline(doc: MapDocumentModel): OutlineItem[] {
  return [...projectMainOutline(doc), ...projectDetachedOutline(doc)];
}

/**
 * Balanced radial layout relative to primary root origin (0, 0).
 * Detached branches appear on the same canvas below the main tree with dashed styling.
 */
export function computeRadialLayout(doc: MapDocumentModel): RadialPositionedNode[] {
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

  const positioned: RadialPositionedNode[] = [];
  const root = nodesById.get(doc.rootNodeId);
  if (!root) {
    return positioned;
  }

  positioned.push({
    node: root,
    x: root.position?.x ?? 0,
    y: root.position?.y ?? 0,
    side: "root",
    isDetached: false,
  });

  const level1 = childrenByParent.get(root.id) ?? [];
  const rightBranches: ChildEdge[] = [];
  const leftBranches: ChildEdge[] = [];
  level1.forEach((edge, idx) => {
    if (idx % 2 === 0) {
      rightBranches.push(edge);
    } else {
      leftBranches.push(edge);
    }
  });

  const HORIZONTAL_STEP = 220;
  const VERTICAL_STEP = 68;

  const placeSubtree = (
    nodeId: string,
    depth: number,
    side: "left" | "right" | "detached",
    yCursor: { value: number },
    isDetached: boolean,
    xOrigin = 0,
  ) => {
    const node = nodesById.get(nodeId);
    if (!node) {
      return;
    }
    const direction = side === "left" ? -1 : 1;
    const x = node.position?.x ?? xOrigin + direction * depth * HORIZONTAL_STEP;
    const y = node.position?.y ?? yCursor.value;
    yCursor.value += VERTICAL_STEP;

    positioned.push({ node, x, y, side, isDetached });

    const children = childrenByParent.get(nodeId) ?? [];
    for (const child of children) {
      placeSubtree(child.target, depth + 1, side, yCursor, isDetached, xOrigin);
    }
  };

  const rightCursor = { value: -((rightBranches.length - 1) * VERTICAL_STEP) / 2 };
  for (const edge of rightBranches) {
    placeSubtree(edge.target, 1, "right", rightCursor, false);
  }

  const leftCursor = { value: -((leftBranches.length - 1) * VERTICAL_STEP) / 2 };
  for (const edge of leftBranches) {
    placeSubtree(edge.target, 1, "left", leftCursor, false);
  }

  // Place detached branches on the same canvas below the primary tree.
  const detachedCursor = { value: 180 };
  for (const detRoot of doc.detachedRootIds) {
    placeSubtree(detRoot, 0, "detached", detachedCursor, true, -240);
  }

  return positioned;
}
