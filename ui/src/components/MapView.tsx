import { useEffect, useRef, type KeyboardEvent, type MouseEvent } from "react";
import { t } from "../i18n";
import {
  computeRadialLayout,
  getDetachedNodeIds,
  type ChildEdge,
  type CrossLinkEdge,
  type MapDocumentModel,
} from "../state/mapState";

export interface MapViewProps {
  doc: MapDocumentModel;
  selectedNodeId: string;
  selectedNodeIds: Set<string>;
  editingNodeId: string | null;
  editDraft: string;
  focusRestoreTick: number;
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
}

export function MapView({
  doc,
  selectedNodeId,
  selectedNodeIds,
  editingNodeId,
  editDraft,
  focusRestoreTick,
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
}: MapViewProps) {
  const positioned = computeRadialLayout(doc);
  const posById = new Map(positioned.map((p) => [p.node.id, p]));
  const detachedIds = getDetachedNodeIds(doc);
  const nodeButtonRefs = useRef<Map<string, HTMLButtonElement>>(new Map());
  const editInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (editingNodeId) {
      editInputRef.current?.focus();
    } else {
      nodeButtonRefs.current.get(selectedNodeId)?.focus();
    }
  }, [editingNodeId, selectedNodeId, focusRestoreTick]);

  const handleNodeClick = (event: MouseEvent<HTMLButtonElement>, nodeId: string) => {
    onSelectNode(nodeId, event.ctrlKey || event.metaKey || event.shiftKey);
  };

  const handleNodeKeyDown = (event: KeyboardEvent<HTMLButtonElement>, nodeId: string) => {
    if (event.key === "Tab") {
      event.preventDefault();
      onAddChild(nodeId);
    } else if (event.key === "Enter") {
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
          const x1 = originX + from.x;
          const y1 = originY + from.y;
          const x2 = originX + to.x;
          const y2 = originY + to.y;
          return (
            <g key={edge.id} className="map-cross-link">
              <line x1={x1} y1={y1} x2={x2} y2={y2} className="map-cross-link-line" />
            </g>
          );
        })}
      </svg>

      <div className="map-nodes-layer">
        {positioned.map(({ node, x, y, side, isDetached }) => {
          const isSelected = selectedNodeIds.has(node.id);
          const isEditing = node.id === editingNodeId;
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
                  data-detached={isDetached ? "true" : undefined}
                  aria-pressed={isSelected}
                  className={`map-node-button${isSelected ? " is-selected" : ""}${
                    isDetached ? " is-detached" : ""
                  }`}
                  onClick={(e) => handleNodeClick(e, node.id)}
                  onDoubleClick={() => onStartEdit(node.id)}
                  onKeyDown={(e) => handleNodeKeyDown(e, node.id)}
                >
                  <span>{node.text}</span>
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
  );
}
