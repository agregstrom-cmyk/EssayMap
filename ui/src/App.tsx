import { useCallback, useEffect, useState } from "react";
import { MapView } from "./components/MapView";
import { OutlineView } from "./components/OutlineView";
import { t } from "./i18n";
import { defaultIpc, type EssayMapIpc } from "./ipc/client";
import {
  addChildNode,
  addSiblingNode,
  createInitialEssayMap,
  editNodeText,
  type MapDocumentModel,
} from "./state/mapState";

export interface AppProps {
  ipc?: EssayMapIpc;
}

export function App({ ipc = defaultIpc }: AppProps = {}) {
  const [doc, setDoc] = useState<MapDocumentModel>(() =>
    createInitialEssayMap(t("ribbon.defaultEssayTitle")),
  );
  const [viewMode, setViewMode] = useState<"map" | "outline">("map");
  const [selectedNodeId, setSelectedNodeId] = useState<string>("n_root");
  const [editingNodeId, setEditingNodeId] = useState<string | null>(null);
  const [editDraft, setEditDraft] = useState<string>("");
  const [statusMessage, setStatusMessage] = useState<string>(() => t("statusBar.saved"));

  const toggleView = useCallback(() => {
    setEditingNodeId(null);
    setViewMode((prev) => (prev === "map" ? "outline" : "map"));
  }, []);

  useEffect(() => {
    const onWindowKeyDown = (event: KeyboardEvent) => {
      if (event.ctrlKey && event.shiftKey && event.key.toLowerCase() === "o") {
        event.preventDefault();
        toggleView();
      }
    };
    window.addEventListener("keydown", onWindowKeyDown);
    return () => window.removeEventListener("keydown", onWindowKeyDown);
  }, [toggleView]);

  const handleAddChild = useCallback((parentId: string) => {
    setDoc((current) => {
      const { doc: nextDoc, newNodeId } = addChildNode(
        current,
        parentId,
        t("ribbon.defaultNodeText"),
      );
      setSelectedNodeId(newNodeId);
      return nextDoc;
    });
  }, []);

  const handleAddSibling = useCallback((targetId: string) => {
    setDoc((current) => {
      const result = addSiblingNode(current, targetId, t("ribbon.defaultNodeText"));
      if (!result) {
        return current;
      }
      setSelectedNodeId(result.newNodeId);
      return result.doc;
    });
  }, []);

  const handleStartEdit = useCallback(
    (nodeId: string) => {
      const node = doc.nodes.find((n) => n.id === nodeId);
      if (!node) {
        return;
      }
      setSelectedNodeId(nodeId);
      setEditingNodeId(nodeId);
      setEditDraft(node.text);
    },
    [doc.nodes],
  );

  const handleCommitEdit = useCallback(() => {
    if (!editingNodeId) {
      return;
    }
    const trimmed = editDraft.trim();
    if (trimmed.length > 0) {
      setDoc((current) => editNodeText(current, editingNodeId, trimmed));
    }
    setEditingNodeId(null);
  }, [editDraft, editingNodeId]);

  const handleCancelEdit = useCallback(() => {
    setEditingNodeId(null);
  }, []);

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
          <button type="button" onClick={toggleView}>
            {t("ribbon.toggleView")}
          </button>
          <button type="button" onClick={() => void handleExportDocx()}>
            {t("ribbon.exportDocx")}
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
              editingNodeId={editingNodeId}
              editDraft={editDraft}
              onSelectNode={setSelectedNodeId}
              onStartEdit={handleStartEdit}
              onEditDraftChange={setEditDraft}
              onCommitEdit={handleCommitEdit}
              onCancelEdit={handleCancelEdit}
              onAddChild={handleAddChild}
              onAddSibling={handleAddSibling}
            />
          ) : (
            <OutlineView
              doc={doc}
              selectedNodeId={selectedNodeId}
              editingNodeId={editingNodeId}
              editDraft={editDraft}
              onSelectNode={setSelectedNodeId}
              onStartEdit={handleStartEdit}
              onEditDraftChange={setEditDraft}
              onCommitEdit={handleCommitEdit}
              onCancelEdit={handleCancelEdit}
              onAddSibling={handleAddSibling}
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
                  setDoc((current) => editNodeText(current, selectedNode.id, e.target.value))
                }
              />
            </label>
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
    </div>
  );
}
