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
  side: "root" | "left" | "right";
}

let nextLocalCounter = 1;

function nextId(prefix: string): string {
  nextLocalCounter += 1;
  return `${prefix}_${nextLocalCounter}`;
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

  const incoming = doc.edges.find(
    (e): e is ChildEdge => e.type === "child" && e.target === targetId,
  );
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

export function projectOutline(doc: MapDocumentModel): OutlineItem[] {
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
    isDetached: boolean,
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
      walk(edge.target, ariaLevel + 1, idx + 1, children.length, isDetached);
    });
  }

  walk(doc.rootNodeId, 1, 1, 1, false);
  return items;
}

/**
 * Minimal balanced radial layout relative to primary root origin (0, 0).
 * Level-1 branches alternate right (+x) and left (-x); deeper children expand outward.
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
    side: "left" | "right",
    yCursor: { value: number },
  ) => {
    const node = nodesById.get(nodeId);
    if (!node) {
      return;
    }
    const direction = side === "right" ? 1 : -1;
    const x = node.position?.x ?? direction * depth * HORIZONTAL_STEP;
    const y = node.position?.y ?? yCursor.value;
    yCursor.value += VERTICAL_STEP;

    positioned.push({ node, x, y, side });

    const children = childrenByParent.get(nodeId) ?? [];
    for (const child of children) {
      placeSubtree(child.target, depth + 1, side, yCursor);
    }
  };

  const rightCursor = { value: -((rightBranches.length - 1) * VERTICAL_STEP) / 2 };
  for (const edge of rightBranches) {
    placeSubtree(edge.target, 1, "right", rightCursor);
  }

  const leftCursor = { value: -((leftBranches.length - 1) * VERTICAL_STEP) / 2 };
  for (const edge of leftBranches) {
    placeSubtree(edge.target, 1, "left", leftCursor);
  }

  return positioned;
}
