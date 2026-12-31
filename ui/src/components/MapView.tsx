import { useEffect, useRef, type KeyboardEvent } from "react";
import { t } from "../i18n";
import { computeRadialLayout, type ChildEdge, type MapDocumentModel } from "../state/mapState";

export interface MapViewProps {
  doc: MapDocumentModel;
  selectedNodeId: string;
  editingNodeId: string | null;
  editDraft: string;
  onSelectNode: (nodeId: string) => void;
  onStartEdit: (nodeId: string) => void;
  onEditDraftChange: (value: string) => void;
  onCommitEdit: () => void;
  onCancelEdit: () => void;
  onAddChild: (parentId: string) => void;
  onAddSibling: (targetId: string) => void;
}

export function MapView({
  doc,
  selectedNodeId,
  editingNodeId,
  editDraft,
  onSelectNode,
  onStartEdit,
  onEditDraftChange,
  onCommitEdit,
  onCancelEdit,
  onAddChild,
  onAddSibling,
}: MapViewProps) {
  const positioned = computeRadialLayout(doc);
  const posById = new Map(positioned.map((p) => [p.node.id, p]));
  const nodeButtonRefs = useRef<Map<string, HTMLButtonElement>>(new Map());
  const editInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (editingNodeId) {
      editInputRef.current?.focus();
    } else {
      nodeButtonRefs.current.get(selectedNodeId)?.focus();
    }
  }, [editingNodeId, selectedNodeId]);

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
    }
  };

  const handleEditKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Enter") {
      event.preventDefault();
      onCommitEdit();
      requestAnimationFrame(() => {
        nodeButtonRefs.current.get(selectedNodeId)?.focus();
      });
    } else if (event.key === "Escape") {
      event.preventDefault();
      onCancelEdit();
      requestAnimationFrame(() => {
        nodeButtonRefs.current.get(selectedNodeId)?.focus();
      });
    }
  };

  const childEdges = doc.edges.filter((e): e is ChildEdge => e.type === "child");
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
          return (
            <line
              key={edge.id}
              x1={originX + from.x}
              y1={originY + from.y}
              x2={originX + to.x}
              y2={originY + to.y}
              className="map-edge-line"
            />
          );
        })}
      </svg>

      <div className="map-nodes-layer">
        {positioned.map(({ node, x, y, side }) => {
          const isSelected = node.id === selectedNodeId;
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
                  aria-pressed={isSelected}
                  className={`map-node-button${isSelected ? " is-selected" : ""}`}
                  onClick={() => onSelectNode(node.id)}
                  onDoubleClick={() => onStartEdit(node.id)}
                  onKeyDown={(e) => handleNodeKeyDown(e, node.id)}
                >
                  {node.text}
                </button>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}
