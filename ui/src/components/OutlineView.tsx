import { useEffect, useRef, type KeyboardEvent } from "react";
import { t } from "../i18n";
import { projectOutline, type MapDocumentModel } from "../state/mapState";

export interface OutlineViewProps {
  doc: MapDocumentModel;
  selectedNodeId: string;
  editingNodeId: string | null;
  editDraft: string;
  onSelectNode: (nodeId: string) => void;
  onStartEdit: (nodeId: string) => void;
  onEditDraftChange: (value: string) => void;
  onCommitEdit: () => void;
  onCancelEdit: () => void;
  onAddSibling: (targetId: string) => void;
}

export function OutlineView({
  doc,
  selectedNodeId,
  editingNodeId,
  editDraft,
  onSelectNode,
  onStartEdit,
  onEditDraftChange,
  onCommitEdit,
  onCancelEdit,
  onAddSibling,
}: OutlineViewProps) {
  const items = projectOutline(doc);
  const itemRefs = useRef<Map<string, HTMLLIElement>>(new Map());
  const editInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (editingNodeId) {
      editInputRef.current?.focus();
    } else {
      itemRefs.current.get(selectedNodeId)?.focus();
    }
  }, [editingNodeId, selectedNodeId]);

  const handleItemKeyDown = (event: KeyboardEvent<HTMLLIElement>, idx: number, nodeId: string) => {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      const next = items[idx + 1];
      if (next) {
        onSelectNode(next.nodeId);
      }
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      const prev = items[idx - 1];
      if (prev) {
        onSelectNode(prev.nodeId);
      }
    } else if (event.key === "F2") {
      event.preventDefault();
      onStartEdit(nodeId);
    } else if (event.key === "Enter") {
      event.preventDefault();
      onAddSibling(nodeId);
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

  return (
    <div className="outline-view-container" data-testid="outline-view">
      <ul role="tree" aria-label={t("statusBar.viewOutline")} className="outline-tree">
        {items.map((item, idx) => {
          const isSelected = item.nodeId === selectedNodeId;
          const isEditing = item.nodeId === editingNodeId;
          const positionAnnouncement = t("a11y.outlineNodePosition", {
            level: item.level,
            position: item.siblingPosition,
            total: item.siblingCount,
          });

          return (
            <li
              key={item.nodeId}
              ref={(el) => {
                if (el) {
                  itemRefs.current.set(item.nodeId, el);
                } else {
                  itemRefs.current.delete(item.nodeId);
                }
              }}
              role="treeitem"
              data-node-id={item.nodeId}
              aria-level={item.level}
              aria-posinset={item.siblingPosition}
              aria-setsize={item.siblingCount}
              aria-selected={isSelected}
              tabIndex={isSelected ? 0 : -1}
              className={`outline-item${isSelected ? " is-selected" : ""}`}
              style={{ paddingLeft: `${(item.level - 1) * 20 + 8}px` }}
              onClick={() => onSelectNode(item.nodeId)}
              onDoubleClick={() => onStartEdit(item.nodeId)}
              onKeyDown={(e) => handleItemKeyDown(e, idx, item.nodeId)}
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
                  className="outline-node-input"
                />
              ) : (
                <>
                  <span className="outline-node-text">{item.text}</span>
                  <span className="sr-only"> ({positionAnnouncement})</span>
                </>
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}
