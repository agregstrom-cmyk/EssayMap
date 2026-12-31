import { useCallback, useEffect, useState } from "react";
import { MapView } from "./components/MapView";
import { OutlineView } from "./components/OutlineView";
import { t } from "./i18n";
import { defaultIpc, type EssayMapIpc } from "./ipc/client";
import {
  addChildNode,
  addCrossLink,
  addSiblingNode,
  copyBranch,
  createInitialEssayMap,
  deleteCrossLink,
  deleteNodeOnly,
  deleteSubtree,
  demoteNode,
  descendantCount,
  disconnectBranch,
  editNodeText,
  pasteBranch,
  promoteNode,
  reconnectBranch,
  reorderSibling,
  type ClipboardBranchModel,
  type CrossLinkEdge,
  type MapDocumentModel,
} from "./state/mapState";

export interface AppProps {
  ipc?: EssayMapIpc;
}

const MAX_UNDO_STEPS = 200;

interface HistoryState {
  past: MapDocumentModel[];
  present: MapDocumentModel;
  future: MapDocumentModel[];
}

function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) {
    return false;
  }
  const tag = target.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || target.isContentEditable;
}

export function App({ ipc = defaultIpc }: AppProps = {}) {
  const [history, setHistory] = useState<HistoryState>(() => ({
    past: [],
    present: createInitialEssayMap(t("ribbon.defaultEssayTitle")),
    future: [],
  }));
  const doc = history.present;

  const [viewMode, setViewMode] = useState<"map" | "outline">("map");
  const [selectedNodeId, setSelectedNodeId] = useState<string>("n_root");
  const [selectedNodeIds, setSelectedNodeIds] = useState<Set<string>>(() => new Set(["n_root"]));
  const [editingNodeId, setEditingNodeId] = useState<string | null>(null);
  const [editDraft, setEditDraft] = useState<string>("");
  const [statusMessage, setStatusMessage] = useState<string>(() => t("statusBar.saved"));
  const [clipboard, setClipboard] = useState<ClipboardBranchModel | null>(null);

  // Application Options (default delete confirmation threshold = 1 descendant).
  const [deleteConfirmThreshold, setDeleteConfirmThreshold] = useState<number>(1);
  const [optionsOpen, setOptionsOpen] = useState<boolean>(false);
  const [thresholdDraft, setThresholdDraft] = useState<string>("1");

  // Pending delete confirmation modal.
  const [pendingDelete, setPendingDelete] = useState<{
    nodeId: string;
    descendants: number;
  } | null>(null);

  // Cross-link modal state.
  const [crossLinkDialogOpen, setCrossLinkDialogOpen] = useState<boolean>(false);
  const [crossLinkTargetId, setCrossLinkTargetId] = useState<string>("");
  const [crossLinkLabel, setCrossLinkLabel] = useState<string>("");
  const [focusRestoreTick, setFocusRestoreTick] = useState<number>(0);

  const restoreWorkspaceFocus = useCallback(() => {
    setFocusRestoreTick((tick) => tick + 1);
  }, []);

  const commitDoc = useCallback((updater: (curr: MapDocumentModel) => MapDocumentModel | null) => {
    setHistory((prev) => {
      const next = updater(prev.present);
      if (!next || next === prev.present) {
        return prev;
      }
      const nextPast = [...prev.past, prev.present];
      if (nextPast.length > MAX_UNDO_STEPS) {
        nextPast.shift();
      }
      return {
        past: nextPast,
        present: next,
        future: [],
      };
    });
  }, []);

  const handleUndo = useCallback(() => {
    setEditingNodeId(null);
    setHistory((prev) => {
      if (prev.past.length === 0) {
        return prev;
      }
      const previous = prev.past[prev.past.length - 1];
      return {
        past: prev.past.slice(0, -1),
        present: previous,
        future: [prev.present, ...prev.future],
      };
    });
  }, []);

  const handleRedo = useCallback(() => {
    setEditingNodeId(null);
    setHistory((prev) => {
      if (prev.future.length === 0) {
        return prev;
      }
      const [next, ...rest] = prev.future;
      return {
        past: [...prev.past, prev.present],
        present: next,
        future: rest,
      };
    });
  }, []);

  const selectSingle = useCallback((nodeId: string) => {
    setSelectedNodeId(nodeId);
    setSelectedNodeIds(new Set([nodeId]));
  }, []);

  const handleSelectNode = useCallback((nodeId: string, multiSelect: boolean) => {
    setSelectedNodeId(nodeId);
    setSelectedNodeIds((prev) => {
      if (!multiSelect) {
        return new Set([nodeId]);
      }
      const next = new Set(prev);
      next.add(nodeId);
      return next;
    });
  }, []);

  const toggleView = useCallback(() => {
    setEditingNodeId(null);
    setViewMode((prev) => (prev === "map" ? "outline" : "map"));
  }, []);

  const handleAddChild = useCallback(
    (parentId: string) => {
      const { doc: nextDoc, newNodeId } = addChildNode(
        doc,
        parentId,
        t("ribbon.defaultNodeText"),
      );
      commitDoc(() => nextDoc);
      selectSingle(newNodeId);
    },
    [commitDoc, doc, selectSingle],
  );

  const handleAddSibling = useCallback(
    (targetId: string) => {
      const result = addSiblingNode(doc, targetId, t("ribbon.defaultNodeText"));
      if (!result) {
        return;
      }
      commitDoc(() => result.doc);
      selectSingle(result.newNodeId);
    },
    [commitDoc, doc, selectSingle],
  );

  const handleStartEdit = useCallback(
    (nodeId: string) => {
      const node = doc.nodes.find((n) => n.id === nodeId);
      if (!node) {
        return;
      }
      selectSingle(nodeId);
      setEditingNodeId(nodeId);
      setEditDraft(node.text);
    },
    [doc.nodes, selectSingle],
  );

  const handleCommitEdit = useCallback(() => {
    if (!editingNodeId) {
      return;
    }
    const targetId = editingNodeId;
    const trimmed = editDraft.trim();
    if (trimmed.length > 0) {
      commitDoc((current) => editNodeText(current, targetId, trimmed));
    }
    setEditingNodeId(null);
  }, [commitDoc, editDraft, editingNodeId]);

  const handleCancelEdit = useCallback(() => {
    setEditingNodeId(null);
  }, []);

  const handleReorderSibling = useCallback(
    (nodeId: string, delta: -1 | 1) => {
      commitDoc((current) => reorderSibling(current, nodeId, delta));
    },
    [commitDoc],
  );

  const handleIndentNode = useCallback(
    (nodeId: string) => {
      commitDoc((current) => demoteNode(current, nodeId));
    },
    [commitDoc],
  );

  const handleOutdentNode = useCallback(
    (nodeId: string) => {
      commitDoc((current) => promoteNode(current, nodeId));
    },
    [commitDoc],
  );

  const executeDeleteSubtree = useCallback(
    (nodeId: string) => {
      commitDoc((current) => deleteSubtree(current, nodeId));
      selectSingle(doc.rootNodeId);
    },
    [commitDoc, doc.rootNodeId, selectSingle],
  );

  const handleRequestDeleteSubtree = useCallback(
    (nodeId: string) => {
      if (nodeId === doc.rootNodeId) {
        return;
      }
      const count = descendantCount(doc, nodeId);
      if (count >= deleteConfirmThreshold && deleteConfirmThreshold > 0) {
        setPendingDelete({ nodeId, descendants: count });
      } else {
        executeDeleteSubtree(nodeId);
      }
    },
    [deleteConfirmThreshold, doc, executeDeleteSubtree],
  );

  const handleDeleteNodeOnly = useCallback(
    (nodeId: string) => {
      if (nodeId === doc.rootNodeId) {
        return;
      }
      commitDoc((current) => deleteNodeOnly(current, nodeId));
      selectSingle(doc.rootNodeId);
    },
    [commitDoc, doc.rootNodeId, selectSingle],
  );

  const handleDisconnect = useCallback(
    (nodeId: string) => {
      commitDoc((current) => disconnectBranch(current, nodeId));
    },
    [commitDoc],
  );

  const handleReconnect = useCallback(
    (detachedRootId: string) => {
      commitDoc((current) => reconnectBranch(current, detachedRootId, current.rootNodeId));
    },
    [commitDoc],
  );

  const handleCopy = useCallback(() => {
    const payload = copyBranch(doc, selectedNodeId);
    if (payload) {
      setClipboard(payload);
    }
  }, [doc, selectedNodeId]);

  const handleCut = useCallback(() => {
    if (selectedNodeId === doc.rootNodeId) {
      return;
    }
    const payload = copyBranch(doc, selectedNodeId);
    if (payload) {
      setClipboard(payload);
      commitDoc((current) => deleteSubtree(current, selectedNodeId));
      selectSingle(doc.rootNodeId);
    }
  }, [commitDoc, doc, selectSingle, selectedNodeId]);

  const handlePaste = useCallback(() => {
    if (!clipboard) {
      return;
    }
    const result = pasteBranch(doc, clipboard, selectedNodeId);
    if (!result) {
      return;
    }
    commitDoc(() => result.doc);
    selectSingle(result.newNodeId);
  }, [clipboard, commitDoc, doc, selectSingle, selectedNodeId]);

  useEffect(() => {
    const onWindowKeyDown = (event: KeyboardEvent) => {
      const key = event.key.toLowerCase();
      if (event.ctrlKey && event.shiftKey && key === "o") {
        event.preventDefault();
        toggleView();
      } else if (event.ctrlKey && event.shiftKey && key === "d") {
        event.preventDefault();
        handleDisconnect(selectedNodeId);
      } else if (event.ctrlKey && !event.shiftKey && key === "z" && !isEditableTarget(event.target)) {
        event.preventDefault();
        handleUndo();
      } else if (event.ctrlKey && !event.shiftKey && key === "y" && !isEditableTarget(event.target)) {
        event.preventDefault();
        handleRedo();
      } else if (event.ctrlKey && !event.shiftKey && key === "c" && !isEditableTarget(event.target)) {
        event.preventDefault();
        handleCopy();
      } else if (event.ctrlKey && !event.shiftKey && key === "x" && !isEditableTarget(event.target)) {
        event.preventDefault();
        handleCut();
      } else if (event.ctrlKey && !event.shiftKey && key === "v" && !isEditableTarget(event.target)) {
        event.preventDefault();
        handlePaste();
      }
    };
    window.addEventListener("keydown", onWindowKeyDown);
    return () => window.removeEventListener("keydown", onWindowKeyDown);
  }, [
    handleCopy,
    handleCut,
    handleDisconnect,
    handlePaste,
    handleRedo,
    handleUndo,
    selectedNodeId,
    toggleView,
  ]);

  const handleOpenOptions = () => {
    setThresholdDraft(String(deleteConfirmThreshold));
    setOptionsOpen(true);
  };

  const handleSaveOptions = () => {
    const parsed = Number.parseInt(thresholdDraft, 10);
    if (!Number.isNaN(parsed) && parsed >= 0) {
      setDeleteConfirmThreshold(parsed);
    }
    setOptionsOpen(false);
    restoreWorkspaceFocus();
  };

  const handleOpenCrossLinkDialog = () => {
    const firstTarget = doc.nodes.find((n) => n.id !== selectedNodeId)?.id ?? "";
    setCrossLinkTargetId(firstTarget);
    setCrossLinkLabel("");
    setCrossLinkDialogOpen(true);
  };

  const handleConfirmCrossLink = () => {
    if (crossLinkTargetId && crossLinkTargetId !== selectedNodeId) {
      commitDoc((current) =>
        addCrossLink(current, selectedNodeId, crossLinkTargetId, crossLinkLabel),
      );
    }
    setCrossLinkDialogOpen(false);
    restoreWorkspaceFocus();
  };

  const handleExportDocx = useCallback(async () => {
    const rootNode = doc.nodes.find((n) => n.id === doc.rootNodeId);
    const title = rootNode?.text ?? t("ribbon.defaultEssayTitle");
    const result = await ipc.exportDocx({
      title,
      documentJson: JSON.stringify(doc),
      applyMapFont: false,
      level4Mode: "multilevelList",
    });
    setStatusMessage(result.message);
  }, [doc, ipc]);

  const selectedNode = doc.nodes.find((n) => n.id === selectedNodeId);
  const isSelectedDetachedRoot = doc.detachedRootIds.includes(selectedNodeId);
  const crossLinks = doc.edges.filter((e): e is CrossLinkEdge => e.type === "cross-link");
  const candidateTargets = doc.nodes.filter((n) => n.id !== selectedNodeId);

  return (
    <div className="essaymap-shell">
      <header aria-label={t("a11y.ribbonLabel")} className="essaymap-header">
        <h1 className="essaymap-title">{t("ribbon.appTitle")}</h1>
        <div role="toolbar" aria-label={t("a11y.ribbonLabel")} className="essaymap-ribbon">
          <button type="button">{t("ribbon.tabFile")}</button>
          <button type="button">{t("ribbon.tabHome")}</button>
          <button type="button">{t("ribbon.tabInsert")}</button>
          <button type="button">{t("ribbon.tabView")}</button>
          <button type="button">{t("ribbon.tabExport")}</button>
          <button type="button" onClick={() => handleAddChild(selectedNodeId)}>
            {t("ribbon.addChild")}
          </button>
          <button type="button" onClick={() => handleAddSibling(selectedNodeId)}>
            {t("ribbon.addSibling")}
          </button>
          <button type="button" onClick={() => handleDisconnect(selectedNodeId)}>
            {t("ribbon.disconnectBranch")}
          </button>
          {isSelectedDetachedRoot && (
            <button type="button" onClick={() => handleReconnect(selectedNodeId)}>
              {t("ribbon.reconnectBranch")}
            </button>
          )}
          <button type="button" onClick={handleOpenCrossLinkDialog} disabled={candidateTargets.length === 0}>
            {t("inspector.addCrossLink")}
          </button>
          <button type="button" onClick={handleUndo} disabled={history.past.length === 0}>
            {t("ribbon.undo")}
          </button>
          <button type="button" onClick={handleRedo} disabled={history.future.length === 0}>
            {t("ribbon.redo")}
          </button>
          <button type="button" onClick={toggleView}>
            {t("ribbon.toggleView")}
          </button>
          <button type="button" onClick={() => void handleExportDocx()}>
            {t("ribbon.exportDocx")}
          </button>
          <button type="button" onClick={handleOpenOptions}>
            {t("ribbon.options")}
          </button>
        </div>
      </header>

      <div className="essaymap-body">
        <nav aria-label={t("tabs.openMapsLabel")} className="essaymap-tabs">
          <button type="button">{t("tabs.mapLibrary")}</button>
        </nav>

        <main aria-label={t("a11y.workspaceLabel")} className="essaymap-workspace">
          {viewMode === "map" ? (
            <MapView
              doc={doc}
              selectedNodeId={selectedNodeId}
              selectedNodeIds={selectedNodeIds}
              editingNodeId={editingNodeId}
              editDraft={editDraft}
              focusRestoreTick={focusRestoreTick}
              onSelectNode={handleSelectNode}
              onStartEdit={handleStartEdit}
              onEditDraftChange={setEditDraft}
              onCommitEdit={handleCommitEdit}
              onCancelEdit={handleCancelEdit}
              onAddChild={handleAddChild}
              onAddSibling={handleAddSibling}
              onReorderSibling={handleReorderSibling}
              onRequestDeleteSubtree={handleRequestDeleteSubtree}
              onDeleteNodeOnly={handleDeleteNodeOnly}
            />
          ) : (
            <OutlineView
              doc={doc}
              selectedNodeId={selectedNodeId}
              editingNodeId={editingNodeId}
              editDraft={editDraft}
              focusRestoreTick={focusRestoreTick}
              onSelectNode={handleSelectNode}
              onStartEdit={handleStartEdit}
              onEditDraftChange={setEditDraft}
              onCommitEdit={handleCommitEdit}
              onCancelEdit={handleCancelEdit}
              onAddSibling={handleAddSibling}
              onIndentNode={handleIndentNode}
              onOutdentNode={handleOutdentNode}
              onReorderSibling={handleReorderSibling}
              onRequestDeleteSubtree={handleRequestDeleteSubtree}
              onDeleteNodeOnly={handleDeleteNodeOnly}
            />
          )}
        </main>

        <aside aria-label={t("inspector.panelTitle")} className="essaymap-inspector">
          <h2>{t("inspector.panelTitle")}</h2>
          {selectedNode && (
            <label className="inspector-field">
              <span>{t("inspector.selectedTitle")}</span>
              <input
                type="text"
                value={selectedNode.text}
                onChange={(e) =>
                  commitDoc((current) => editNodeText(current, selectedNode.id, e.target.value))
                }
              />
            </label>
          )}

          {crossLinks.length > 0 && (
            <div className="inspector-cross-links">
              <h3>{t("inspector.crossLinks")}</h3>
              <ul>
                {crossLinks.map((xl) => {
                  const src = doc.nodes.find((n) => n.id === xl.source)?.text ?? xl.source;
                  const tgt = doc.nodes.find((n) => n.id === xl.target)?.text ?? xl.target;
                  return (
                    <li key={xl.id} className="inspector-cross-link-item">
                      <span>
                        {src} → {tgt}
                        {xl.label ? `: ${xl.label}` : ""}
                      </span>
                      <button
                        type="button"
                        onClick={() => commitDoc((current) => deleteCrossLink(current, xl.id))}
                      >
                        {t("inspector.deleteCrossLink")}
                      </button>
                    </li>
                  );
                })}
              </ul>
            </div>
          )}
        </aside>
      </div>

      <footer aria-label={t("a11y.statusBarLabel")} className="essaymap-statusbar">
        <span role="status" aria-live="polite">
          {statusMessage}
        </span>
        <span>{t("statusBar.nodeCount", { count: doc.nodes.length })}</span>
        <span>{viewMode === "map" ? t("statusBar.viewMap") : t("statusBar.viewOutline")}</span>
      </footer>

      {pendingDelete && (
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="delete-branch-dialog-title"
          className="modal-backdrop"
        >
          <div className="modal-card">
            <h2 id="delete-branch-dialog-title">{t("dialogs.deleteBranchTitle")}</h2>
            <p>{t("dialogs.deleteBranchConfirm", { count: pendingDelete.descendants })}</p>
            <div className="modal-actions">
              <button
                type="button"
                onClick={() => {
                  setPendingDelete(null);
                  restoreWorkspaceFocus();
                }}
              >
                {t("dialogs.cancel")}
              </button>
              <button
                type="button"
                onClick={() => {
                  const id = pendingDelete.nodeId;
                  setPendingDelete(null);
                  executeDeleteSubtree(id);
                  restoreWorkspaceFocus();
                }}
              >
                {t("dialogs.confirm")}
              </button>
            </div>
          </div>
        </div>
      )}

      {optionsOpen && (
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="options-dialog-title"
          className="modal-backdrop"
        >
          <div className="modal-card">
            <h2 id="options-dialog-title">{t("options.title")}</h2>
            <label className="inspector-field">
              <span>{t("options.deleteThresholdLabel")}</span>
              <input
                type="number"
                min={0}
                value={thresholdDraft}
                onChange={(e) => setThresholdDraft(e.target.value)}
              />
            </label>
            <div className="modal-actions">
              <button
                type="button"
                onClick={() => {
                  setOptionsOpen(false);
                  restoreWorkspaceFocus();
                }}
              >
                {t("dialogs.cancel")}
              </button>
              <button type="button" onClick={handleSaveOptions}>
                {t("dialogs.confirm")}
              </button>
            </div>
          </div>
        </div>
      )}

      {crossLinkDialogOpen && (
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="cross-link-dialog-title"
          className="modal-backdrop"
        >
          <div className="modal-card">
            <h2 id="cross-link-dialog-title">{t("dialogs.crossLinkTitle")}</h2>
            <label className="inspector-field">
              <span>{t("dialogs.targetNodeLabel")}</span>
              <select
                value={crossLinkTargetId}
                onChange={(e) => setCrossLinkTargetId(e.target.value)}
              >
                {candidateTargets.map((node) => (
                  <option key={node.id} value={node.id}>
                    {node.text}
                  </option>
                ))}
              </select>
            </label>
            <label className="inspector-field">
              <span>{t("dialogs.crossLinkLabel")}</span>
              <input
                type="text"
                value={crossLinkLabel}
                onChange={(e) => setCrossLinkLabel(e.target.value)}
              />
            </label>
            <div className="modal-actions">
              <button
                type="button"
                onClick={() => {
                  setCrossLinkDialogOpen(false);
                  restoreWorkspaceFocus();
                }}
              >
                {t("dialogs.cancel")}
              </button>
              <button type="button" onClick={handleConfirmCrossLink}>
                {t("dialogs.confirm")}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
