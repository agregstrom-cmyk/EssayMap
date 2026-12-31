import {
  useEffect,
  useRef,
  type CSSProperties,
  type KeyboardEvent,
  type MouseEvent,
  type PointerEvent as ReactPointerEvent,
} from "react";
import { t } from "../i18n";
import {
  computeRadialLayout,
  getDetachedNodeIds,
  type ChildEdge,
  type CrossLinkEdge,
  type MapDocumentModel,
  type Position,
} from "../state/mapState";
import { getCuratedIcon } from "../state/richContent";

export interface MapViewProps {
  doc: MapDocumentModel;
  zoom: number;
  viewport: Position;
  selectedNodeId: string;
  selectedNodeIds: Set<string>;
  editingNodeId: string | null;
  editDraft: string;
  focusRestoreTick: number;
  suppressAutoFocus?: boolean;
  onSelectNode: (nodeId: string, multiSelect: boolean) => void;
  onStartEdit: (nodeId: string) => void;
  onEditDraftChange: (value: string) => void;
  onCommitEdit: () => void;
  onCancelEdit: () => void;
  onAddChild: (parentId: string) => void;
  onAddSibling: (targetId: string) => void;
  onReorderSibling: (nodeId: string, delta: -1 | 1) => void;
  onRequestDeleteSubtree: (nodeId: string) => void;
  onDeleteNodeOnly: (nodeId: string) => void;
  onMoveNodeSubtree: (nodeId: string, dx: number, dy: number) => void;
}

export function MapView({
  doc,
  zoom,
  viewport,
  selectedNodeId,
  selectedNodeIds,
  editingNodeId,
  editDraft,
  focusRestoreTick,
  suppressAutoFocus = false,
  onSelectNode,
  onStartEdit,
  onEditDraftChange,
  onCommitEdit,
  onCancelEdit,
  onAddChild,
  onAddSibling,
  onReorderSibling,
  onRequestDeleteSubtree,
  onDeleteNodeOnly,
  onMoveNodeSubtree,
}: MapViewProps) {
  const positioned = computeRadialLayout(doc, true);
  const posById = new Map(positioned.map((p) => [p.node.id, p]));
  const detachedIds = getDetachedNodeIds(doc);
  const nodeButtonRefs = useRef<Map<string, HTMLButtonElement>>(new Map());
  const editInputRef = useRef<HTMLInputElement | null>(null);
  const dragSuppressClickRef = useRef<boolean>(false);

  useEffect(() => {
    if (suppressAutoFocus) {
      return;
    }
    if (editingNodeId) {
      editInputRef.current?.focus();
    } else {
      nodeButtonRefs.current.get(selectedNodeId)?.focus();
    }
  }, [editingNodeId, selectedNodeId, focusRestoreTick, suppressAutoFocus]);

  const handleNodePointerDown = (
    event: ReactPointerEvent<HTMLButtonElement>,
    nodeId: string,
  ) => {
    if (event.button !== 0 || editingNodeId) {
      return;
    }
    const startX = event.clientX;
    const startY = event.clientY;
    let lastX = startX;
    let lastY = startY;
    let dragged = false;

    const onPointerMove = (moveEvent: PointerEvent) => {
      lastX = moveEvent.clientX;
      lastY = moveEvent.clientY;
      if (Math.hypot(lastX - startX, lastY - startY) >= 4) {
        dragged = true;
      }
    };

    const onPointerUp = (upEvent: PointerEvent) => {
      window.removeEventListener("pointermove", onPointerMove);
      window.removeEventListener("pointerup", onPointerUp);
      const totalDx = (upEvent.clientX - startX) / zoom;
      const totalDy = (upEvent.clientY - startY) / zoom;
      if (dragged && (Math.abs(totalDx) >= 1 || Math.abs(totalDy) >= 1)) {
        dragSuppressClickRef.current = true;
        onMoveNodeSubtree(nodeId, totalDx, totalDy);
      }
    };

    window.addEventListener("pointermove", onPointerMove);
    window.addEventListener("pointerup", onPointerUp);
  };

  const handleNodeClick = (event: MouseEvent<HTMLButtonElement>, nodeId: string) => {
    if (dragSuppressClickRef.current) {
      dragSuppressClickRef.current = false;
      return;
    }
    onSelectNode(nodeId, event.ctrlKey || event.metaKey || event.shiftKey);
  };

  const handleNodeKeyDown = (event: KeyboardEvent<HTMLButtonElement>, nodeId: string) => {
    if (event.ctrlKey || event.metaKey) {
      return;
    }
    if (event.key === "Tab" && !event.altKey) {
      event.preventDefault();
      onAddChild(nodeId);
    } else if (event.key === "Enter" && !event.altKey) {
      event.preventDefault();
      onAddSibling(nodeId);
    } else if (event.key === "F2") {
      event.preventDefault();
      onStartEdit(nodeId);
    } else if (event.altKey && event.key === "ArrowUp") {
      event.preventDefault();
      onReorderSibling(nodeId, -1);
    } else if (event.altKey && event.key === "ArrowDown") {
      event.preventDefault();
      onReorderSibling(nodeId, 1);
    } else if (event.key === "Delete" && event.shiftKey) {
      event.preventDefault();
      onDeleteNodeOnly(nodeId);
    } else if (event.key === "Delete") {
      event.preventDefault();
      onRequestDeleteSubtree(nodeId);
    }
  };

  const handleEditKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Enter") {
      event.preventDefault();
      onCommitEdit();
    } else if (event.key === "Escape") {
      event.preventDefault();
      onCancelEdit();
    }
  };

  const childEdges = doc.edges.filter((e): e is ChildEdge => e.type === "child");
  const crossLinks = doc.edges.filter((e): e is CrossLinkEdge => e.type === "cross-link");
  const originX = 480;
  const originY = 300;

  return (
    <div
      className="map-view-canvas"
      data-testid="map-view-canvas"
      role="region"
      aria-label={t("statusBar.viewMap")}
    >
      <div
        className="map-viewport-stage"
        style={{
          transform: `translate(${viewport.x}px, ${viewport.y}px) scale(${zoom})`,
          transformOrigin: "center center",
        }}
      >
        <svg className="map-edges-svg" aria-hidden="true" viewBox="0 0 960 600">
          {childEdges.map((edge) => {
            const from = posById.get(edge.source);
            const to = posById.get(edge.target);
            if (!from || !to) {
              return null;
            }
            const isDetachedEdge = detachedIds.has(edge.source) || detachedIds.has(edge.target);
            return (
              <line
                key={edge.id}
                x1={originX + from.x}
                y1={originY + from.y}
                x2={originX + to.x}
                y2={originY + to.y}
                className={`map-edge-line${isDetachedEdge ? " is-detached" : ""}`}
              />
            );
          })}

          {crossLinks.map((edge) => {
            const from = posById.get(edge.source);
            const to = posById.get(edge.target);
            if (!from || !to) {
              return null;
            }
            return (
              <g key={edge.id} className="map-cross-link">
                <line
                  x1={originX + from.x}
                  y1={originY + from.y}
                  x2={originX + to.x}
                  y2={originY + to.y}
                  className="map-cross-link-line"
                />
              </g>
            );
          })}
        </svg>

        <div className="map-nodes-layer">
          {positioned.map(({ node, x, y, side, isDetached, hiddenDescendantCount }) => {
            const isSelected = selectedNodeIds.has(node.id);
            const isEditing = node.id === editingNodeId;
            const iconMeta = getCuratedIcon(node.icon);
            const nodeShape = node.style?.shape ?? "rounded";
            const nodeAlignment = node.style?.alignment ?? "left";
            const buttonStyle: CSSProperties = {
              ...(node.style?.fontSize ? { fontSize: `${node.style.fontSize}px` } : {}),
              ...(node.style?.alignment
                ? {
                    textAlign:
                      node.style.alignment === "centre" ? "center" : node.style.alignment,
                  }
                : {}),
              ...(node.style?.fillColour ? { backgroundColor: node.style.fillColour } : {}),
              ...(node.style?.borderColour ? { borderColor: node.style.borderColour } : {}),
              ...(node.style?.colour ? { color: node.style.colour } : {}),
              ...(node.style?.bold ? { fontWeight: 700 } : {}),
            };
            return (
              <div
                key={node.id}
                className={`map-node-wrapper map-node-${side}`}
                style={{
                  left: `${originX + x}px`,
                  top: `${originY + y}px`,
                }}
              >
                {isEditing ? (
                  <input
                    ref={editInputRef}
                    type="text"
                    aria-label={t("inspector.nodeText")}
                    value={editDraft}
                    onChange={(e) => onEditDraftChange(e.target.value)}
                    onKeyDown={handleEditKeyDown}
                    onBlur={onCommitEdit}
                    className="map-node-input"
                  />
                ) : (
                  <button
                    ref={(el) => {
                      if (el) {
                        nodeButtonRefs.current.set(node.id, el);
                      } else {
                        nodeButtonRefs.current.delete(node.id);
                      }
                    }}
                    type="button"
                    data-node-id={node.id}
                    data-layout-mode={node.layoutMode}
                    data-detached={isDetached ? "true" : undefined}
                    data-shape={nodeShape}
                    data-alignment={nodeAlignment}
                    data-icon={iconMeta ? iconMeta.id : undefined}
                    aria-pressed={isSelected}
                    style={buttonStyle}
                    className={`map-node-button shape-${nodeShape}${
                      isSelected ? " is-selected" : ""
                    }${isDetached ? " is-detached" : ""}`}
                    onPointerDown={(e) => handleNodePointerDown(e, node.id)}
                    onClick={(e) => handleNodeClick(e, node.id)}
                    onDoubleClick={() => onStartEdit(node.id)}
                    onKeyDown={(e) => handleNodeKeyDown(e, node.id)}
                  >
                    {iconMeta && (
                      <span className="node-icon-badge">
                        <svg
                          aria-hidden="true"
                          viewBox="0 0 24 24"
                          width="14"
                          height="14"
                          fill="none"
                          stroke="currentColor"
                          strokeWidth="2"
                          className="node-icon-svg"
                        >
                          <path d={iconMeta.glyphPath} />
                        </svg>
                        <span className="sr-only">{iconMeta.label} </span>
                      </span>
                    )}
                    <span>{node.text}</span>
                    {hiddenDescendantCount > 0 && (
                      <span className="collapsed-badge"> +{hiddenDescendantCount}</span>
                    )}
                    {isDetached && (
                      <span className="detached-badge"> ({t("a11y.detachedState")})</span>
                    )}
                  </button>
                )}
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
