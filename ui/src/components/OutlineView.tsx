import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { t } from "../i18n";
import {
  projectDetachedOutline,
  projectMainOutline,
  type MapDocumentModel,
  type OutlineItem,
} from "../state/mapState";

export interface OutlineViewProps {
  doc: MapDocumentModel;
  selectedNodeId: string;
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
  onIndentNode: (nodeId: string) => void;
  onOutdentNode: (nodeId: string) => void;
  onReorderSibling: (nodeId: string, delta: -1 | 1) => void;
  onRequestDeleteSubtree: (nodeId: string) => void;
  onDeleteNodeOnly: (nodeId: string) => void;
}

export function OutlineView({
  doc,
  selectedNodeId,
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
  onIndentNode,
  onOutdentNode,
  onReorderSibling,
  onRequestDeleteSubtree,
  onDeleteNodeOnly,
}: OutlineViewProps) {
  const mainItems = projectMainOutline(doc);
  const detachedItems = projectDetachedOutline(doc);
  const [unlinkedExpanded, setUnlinkedExpanded] = useState(true);
  const itemRefs = useRef<Map<string, HTMLLIElement>>(new Map());
  const editInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (suppressAutoFocus) {
      return;
    }
    if (editingNodeId) {
      editInputRef.current?.focus();
    } else {
      itemRefs.current.get(selectedNodeId)?.focus();
    }
  }, [editingNodeId, selectedNodeId, focusRestoreTick, suppressAutoFocus]);

  const handleItemKeyDown = (
    event: KeyboardEvent<HTMLLIElement>,
    list: OutlineItem[],
    idx: number,
    nodeId: string,
  ) => {
    if (editingNodeId || event.ctrlKey || event.metaKey) {
      return;
    }
    if (event.altKey && event.key === "ArrowUp") {
      event.preventDefault();
      onReorderSibling(nodeId, -1);
    } else if (event.altKey && event.key === "ArrowDown") {
      event.preventDefault();
      onReorderSibling(nodeId, 1);
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      const next = list[idx + 1];
      if (next) {
        onSelectNode(next.nodeId, false);
      }
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      const prev = list[idx - 1];
      if (prev) {
        onSelectNode(prev.nodeId, false);
      }
    } else if (event.key === "Tab" && event.shiftKey && !event.altKey) {
      event.preventDefault();
      onOutdentNode(nodeId);
    } else if (event.key === "Tab" && !event.altKey) {
      event.preventDefault();
      onIndentNode(nodeId);
    } else if (event.key === "Insert") {
      event.preventDefault();
      onAddChild(nodeId);
    } else if (event.key === "F2") {
      event.preventDefault();
      onStartEdit(nodeId);
    } else if (event.key === "Enter" && !event.altKey) {
      event.preventDefault();
      onAddSibling(nodeId);
    } else if (event.key === "Delete" && event.shiftKey) {
      event.preventDefault();
      onDeleteNodeOnly(nodeId);
    } else if (event.key === "Delete") {
      event.preventDefault();
      onRequestDeleteSubtree(nodeId);
    }
  };

  const handleEditKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    event.stopPropagation();
    if (event.key === "Enter") {
      event.preventDefault();
      onCommitEdit();
    } else if (event.key === "Escape") {
      event.preventDefault();
      onCancelEdit();
    }
  };

  const renderTreeItems = (list: OutlineItem[]) =>
    list.map((item, idx) => {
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
          data-detached={item.isDetached ? "true" : undefined}
          aria-level={item.level}
          aria-posinset={item.siblingPosition}
          aria-setsize={item.siblingCount}
          aria-selected={isSelected}
          tabIndex={isSelected ? 0 : -1}
          className={`outline-item${isSelected ? " is-selected" : ""}${
            item.isDetached ? " is-detached" : ""
          }`}
          style={{ paddingLeft: `${(item.level - 1) * 20 + 8}px` }}
          onClick={(e) => onSelectNode(item.nodeId, e.ctrlKey || e.metaKey)}
          onDoubleClick={() => onStartEdit(item.nodeId)}
          onKeyDown={(e) => handleItemKeyDown(e, list, idx, item.nodeId)}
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
              {item.iconLabel && (
                <span className="node-icon-badge"> [{item.iconLabel}]</span>
              )}
              {item.hasNotes && (
                <span className="notes-badge"> ({t("a11y.hasNotes")})</span>
              )}
              {item.isDetached && (
                <span className="detached-badge"> ({t("a11y.detachedState")})</span>
              )}
              <span className="sr-only"> ({positionAnnouncement})</span>
            </>
          )}
        </li>
      );
    });

  return (
    <div className="outline-view-container" data-testid="outline-view">
      <ul role="tree" aria-label={t("statusBar.viewOutline")} className="outline-tree">
        {renderTreeItems(mainItems)}
      </ul>

      {detachedItems.length > 0 && (
        <section
          role="region"
          aria-label={t("a11y.unlinkedIdeasHeading")}
          className="unlinked-ideas-section"
        >
          <button
            type="button"
            aria-expanded={unlinkedExpanded}
            className="unlinked-ideas-toggle"
            onClick={() => setUnlinkedExpanded((prev) => !prev)}
          >
            {t("a11y.unlinkedIdeasHeading")} ({doc.detachedRootIds.length})
          </button>
          {unlinkedExpanded && (
            <ul
              role="tree"
              aria-label={t("a11y.unlinkedIdeasHeading")}
              className="outline-tree"
            >
              {renderTreeItems(detachedItems)}
            </ul>
          )}
        </section>
      )}
    </div>
  );
}
