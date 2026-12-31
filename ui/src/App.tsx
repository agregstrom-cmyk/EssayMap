import { useCallback, useEffect, useRef, useState, type CSSProperties } from "react";
import { MapView } from "./components/MapView";
import { OutlineView } from "./components/OutlineView";
import { t } from "./i18n";
import { defaultIpc, type EssayMapIpc } from "./ipc/client";
import {
  addChildNode,
  addCrossLink,
  addSiblingNode,
  computeFitViewport,
  computeRadialLayout,
  copyBranch,
  createInitialEssayMap,
  deleteCrossLink,
  deleteNodeOnly,
  deleteSubtree,
  demoteNode,
  descendantCount,
  disconnectBranch,
  editNodeNote,
  editNodeText,
  moveNodeSubtree,
  pasteBranch,
  promoteNode,
  reapplyAutomaticLayout,
  reconnectBranch,
  reorderSibling,
  resolveManualCollisions,
  setNodeCollapsed,
  type ClipboardBranchModel,
  type CrossLinkEdge,
  type MapDocumentModel,
  type Position,
} from "./state/mapState";
import {
  CUSTOMISABLE_SHORTCUT_ACTIONS,
  DEFAULT_SHORTCUTS,
  findShortcutConflict,
  getShortcutKeys,
  matchesShortcut,
  normaliseShortcutKeys,
  type ShortcutAction,
  type ShortcutBinding,
  type ShortcutConflict,
} from "./state/shortcuts";

export interface AppProps {
  ipc?: EssayMapIpc;
}

type ThemeMode = "light" | "dark" | "high-contrast";
type RibbonSection = "file" | "home" | "insert" | "view" | "export";

const MAX_UNDO_STEPS = 200;
const MIN_ZOOM = 0.1;
const MAX_ZOOM = 5.0;
const ZOOM_STEP = 0.1;
const PREFS_STORAGE_KEY = "essaymap.preferences.v1";
const FALLBACK_FONT = "Segoe UI";

interface HistoryState {
  past: MapDocumentModel[];
  present: MapDocumentModel;
  future: MapDocumentModel[];
}

interface OpenMapTab {
  id: string;
  history: HistoryState;
  savedDoc: MapDocumentModel;
  viewMode: "map" | "outline";
  zoom: number;
  viewport: Position;
  selectedNodeId: string;
  selectedNodeIds: Set<string>;
  editingNodeId: string | null;
  editDraft: string;
}

interface StoredPreferences {
  theme: ThemeMode;
  contentFont: string;
  textScalePercent: number;
  deleteConfirmThreshold: number;
  inspectorOpen: boolean;
  shortcuts: ShortcutBinding[];
}

function loadStoredPreferences(): StoredPreferences {
  const defaults: StoredPreferences = {
    theme: "light",
    contentFont: FALLBACK_FONT,
    textScalePercent: 100,
    deleteConfirmThreshold: 1,
    inspectorOpen: true,
    shortcuts: DEFAULT_SHORTCUTS,
  };
  if (typeof window === "undefined" || !window.localStorage) {
    return defaults;
  }
  try {
    const raw = window.localStorage.getItem(PREFS_STORAGE_KEY);
    if (!raw) {
      return defaults;
    }
    const parsed = JSON.parse(raw) as Partial<StoredPreferences>;
    return {
      theme:
        parsed.theme === "dark" || parsed.theme === "high-contrast" ? parsed.theme : "light",
      contentFont:
        typeof parsed.contentFont === "string" && parsed.contentFont.trim().length > 0
          ? parsed.contentFont
          : FALLBACK_FONT,
      textScalePercent:
        typeof parsed.textScalePercent === "number" &&
        parsed.textScalePercent >= 100 &&
        parsed.textScalePercent <= 200
          ? parsed.textScalePercent
          : 100,
      deleteConfirmThreshold:
        typeof parsed.deleteConfirmThreshold === "number" && parsed.deleteConfirmThreshold >= 0
          ? parsed.deleteConfirmThreshold
          : 1,
      inspectorOpen: typeof parsed.inspectorOpen === "boolean" ? parsed.inspectorOpen : true,
      shortcuts:
        Array.isArray(parsed.shortcuts) && parsed.shortcuts.length > 0
          ? parsed.shortcuts
          : DEFAULT_SHORTCUTS,
    };
  } catch {
    return defaults;
  }
}

function saveStoredPreferences(prefs: StoredPreferences): void {
  if (typeof window === "undefined" || !window.localStorage) {
    return;
  }
  try {
    window.localStorage.setItem(PREFS_STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    // Ignore storage quota or sandbox restrictions.
  }
}

function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) {
    return false;
  }
  const tag = target.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || target.isContentEditable;
}

function clampZoom(value: number): number {
  return Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, Math.round(value * 100) / 100));
}

function createOpenMapTab(id: string, title: string): OpenMapTab {
  const initialDoc = createInitialEssayMap(title);
  return {
    id,
    history: {
      past: [],
      present: initialDoc,
      future: [],
    },
    savedDoc: initialDoc,
    viewMode: "map",
    zoom: 1.0,
    viewport: { x: 0, y: 0 },
    selectedNodeId: "n_root",
    selectedNodeIds: new Set(["n_root"]),
    editingNodeId: null,
    editDraft: "",
  };
}

function getTabTitle(tab: OpenMapTab): string {
  const root = tab.history.present.nodes.find((n) => n.id === tab.history.present.rootNodeId);
  return root?.text.trim() ? root.text : t("ribbon.defaultEssayTitle");
}

export function App({ ipc = defaultIpc }: AppProps = {}) {
  const nextTabIdRef = useRef<number>(2);
  const [tabs, setTabs] = useState<OpenMapTab[]>(() => [
    createOpenMapTab("tab_1", t("ribbon.defaultEssayTitle")),
  ]);
  const [activeTabId, setActiveTabId] = useState<string>("tab_1");

  const activeTab = tabs.find((tab) => tab.id === activeTabId) ?? tabs[0];
  const doc = activeTab.history.present;
  const viewMode = activeTab.viewMode;
  const zoom = activeTab.zoom;
  const viewport = activeTab.viewport;
  const selectedNodeId = activeTab.selectedNodeId;
  const selectedNodeIds = activeTab.selectedNodeIds;
  const editingNodeId = activeTab.editingNodeId;
  const editDraft = activeTab.editDraft;

  const [statusMessage, setStatusMessage] = useState<string>(() => t("statusBar.saved"));
  const [clipboard, setClipboard] = useState<ClipboardBranchModel | null>(null);
  const [activeRibbonTab, setActiveRibbonTab] = useState<RibbonSection>("home");
  const [overflowOpen, setOverflowOpen] = useState<boolean>(false);

  // Persistent workspace preferences (M4).
  const initialPrefs = useRef<StoredPreferences>(loadStoredPreferences());
  const [theme, setTheme] = useState<ThemeMode>(initialPrefs.current.theme);
  const [contentFont, setContentFont] = useState<string>(initialPrefs.current.contentFont);
  const [textScalePercent, setTextScalePercent] = useState<number>(
    initialPrefs.current.textScalePercent,
  );
  const [deleteConfirmThreshold, setDeleteConfirmThreshold] = useState<number>(
    initialPrefs.current.deleteConfirmThreshold,
  );
  const [inspectorOpen, setInspectorOpen] = useState<boolean>(initialPrefs.current.inspectorOpen);
  const [shortcuts, setShortcuts] = useState<ShortcutBinding[]>(initialPrefs.current.shortcuts);

  // Responsive viewport width breakpoints (<1500px overlay inspector, <1200px compact tabs/overflow).
  const [windowWidth, setWindowWidth] = useState<number>(() =>
    typeof window !== "undefined" ? window.innerWidth : 1600,
  );

  useEffect(() => {
    const onResize = () => {
      setWindowWidth(window.innerWidth);
    };
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  useEffect(() => {
    saveStoredPreferences({
      theme,
      contentFont,
      textScalePercent,
      deleteConfirmThreshold,
      inspectorOpen,
      shortcuts,
    });
  }, [theme, contentFont, textScalePercent, deleteConfirmThreshold, inspectorOpen, shortcuts]);

  // Application Options dialog draft state.
  const [optionsOpen, setOptionsOpen] = useState<boolean>(false);
  const [thresholdDraft, setThresholdDraft] = useState<string>("1");
  const [themeDraft, setThemeDraft] = useState<ThemeMode>("light");
  const [fontDraft, setFontDraft] = useState<string>(FALLBACK_FONT);
  const [textScaleDraft, setTextScaleDraft] = useState<string>("100");
  const [shortcutDrafts, setShortcutDrafts] = useState<Record<string, string>>({});
  const [shortcutConflict, setShortcutConflict] = useState<ShortcutConflict | null>(null);

  // Pending delete confirmation modal.
  const [pendingDelete, setPendingDelete] = useState<{
    nodeId: string;
    descendants: number;
  } | null>(null);

  // Pending close dirty tab confirmation modal.
  const [pendingCloseTabId, setPendingCloseTabId] = useState<string | null>(null);

  // Cross-link modal state.
  const [crossLinkDialogOpen, setCrossLinkDialogOpen] = useState<boolean>(false);
  const [crossLinkTargetId, setCrossLinkTargetId] = useState<string>("");
  const [crossLinkLabel, setCrossLinkLabel] = useState<string>("");

  // Reapply automatic layout confirmation modal (§7.5).
  const [reapplyDialogOpen, setReapplyDialogOpen] = useState<boolean>(false);

  const [focusRestoreTick, setFocusRestoreTick] = useState<number>(0);

  const restoreWorkspaceFocus = useCallback(() => {
    setFocusRestoreTick((tick) => tick + 1);
  }, []);

  const updateActiveTab = useCallback(
    (updater: (tab: OpenMapTab) => OpenMapTab) => {
      setTabs((prev) =>
        prev.map((tab) => (tab.id === activeTab.id ? updater(tab) : tab)),
      );
    },
    [activeTab.id],
  );

  const commitDoc = useCallback(
    (updater: (curr: MapDocumentModel) => MapDocumentModel | null) => {
      updateActiveTab((tab) => {
        const next = updater(tab.history.present);
        if (!next || next === tab.history.present) {
          return tab;
        }
        const nextPast = [...tab.history.past, tab.history.present];
        if (nextPast.length > MAX_UNDO_STEPS) {
          nextPast.shift();
        }
        return {
          ...tab,
          history: {
            past: nextPast,
            present: next,
            future: [],
          },
        };
      });
    },
    [updateActiveTab],
  );

  const updateViewOnly = useCallback(
    (updater: (curr: MapDocumentModel) => MapDocumentModel) => {
      updateActiveTab((tab) => ({
        ...tab,
        history: {
          ...tab.history,
          present: updater(tab.history.present),
        },
      }));
    },
    [updateActiveTab],
  );

  const handleUndo = useCallback(() => {
    updateActiveTab((tab) => {
      if (tab.history.past.length === 0) {
        return { ...tab, editingNodeId: null };
      }
      const previous = tab.history.past[tab.history.past.length - 1];
      return {
        ...tab,
        editingNodeId: null,
        history: {
          past: tab.history.past.slice(0, -1),
          present: previous,
          future: [tab.history.present, ...tab.history.future],
        },
      };
    });
  }, [updateActiveTab]);

  const handleRedo = useCallback(() => {
    updateActiveTab((tab) => {
      if (tab.history.future.length === 0) {
        return { ...tab, editingNodeId: null };
      }
      const [next, ...rest] = tab.history.future;
      return {
        ...tab,
        editingNodeId: null,
        history: {
          past: [...tab.history.past, tab.history.present],
          present: next,
          future: rest,
        },
      };
    });
  }, [updateActiveTab]);

  const selectSingle = useCallback(
    (nodeId: string) => {
      updateActiveTab((tab) => ({
        ...tab,
        selectedNodeId: nodeId,
        selectedNodeIds: new Set([nodeId]),
      }));
    },
    [updateActiveTab],
  );

  const handleSelectNode = useCallback(
    (nodeId: string, multiSelect: boolean) => {
      updateActiveTab((tab) => {
        const nextSet = multiSelect ? new Set(tab.selectedNodeIds) : new Set<string>();
        nextSet.add(nodeId);
        return {
          ...tab,
          selectedNodeId: nodeId,
          selectedNodeIds: nextSet,
        };
      });
    },
    [updateActiveTab],
  );

  const handleNewMap = useCallback(() => {
    const newId = `tab_${nextTabIdRef.current++}`;
    const newTab = createOpenMapTab(newId, t("ribbon.defaultEssayTitle"));
    setTabs((prev) => [...prev, newTab]);
    setActiveTabId(newId);
  }, []);

  const handleCycleTab = useCallback(
    (delta: 1 | -1) => {
      if (tabs.length <= 1) {
        return;
      }
      const currentIdx = tabs.findIndex((tab) => tab.id === activeTab.id);
      const nextIdx = (currentIdx + delta + tabs.length) % tabs.length;
      setActiveTabId(tabs[nextIdx].id);
    },
    [activeTab.id, tabs],
  );

  const closeTabImmediately = useCallback(
    (tabId: string) => {
      setTabs((prev) => {
        if (prev.length <= 1) {
          const replacementId = `tab_${nextTabIdRef.current++}`;
          const fresh = createOpenMapTab(replacementId, t("ribbon.defaultEssayTitle"));
          setActiveTabId(replacementId);
          return [fresh];
        }
        const idx = prev.findIndex((tab) => tab.id === tabId);
        const remaining = prev.filter((tab) => tab.id !== tabId);
        if (tabId === activeTab.id) {
          const nextActive = remaining[Math.max(0, idx - 1)] ?? remaining[0];
          setActiveTabId(nextActive.id);
        }
        return remaining;
      });
    },
    [activeTab.id],
  );

  const handleRequestCloseTab = useCallback(
    (tabId: string) => {
      const target = tabs.find((tab) => tab.id === tabId);
      if (!target) {
        return;
      }
      const isDirty = target.history.present !== target.savedDoc;
      if (isDirty) {
        setPendingCloseTabId(tabId);
      } else {
        closeTabImmediately(tabId);
      }
    },
    [closeTabImmediately, tabs],
  );

  const toggleView = useCallback(() => {
    updateActiveTab((tab) => ({
      ...tab,
      editingNodeId: null,
      viewMode: tab.viewMode === "map" ? "outline" : "map",
    }));
  }, [updateActiveTab]);

  const handleZoomIn = useCallback(() => {
    updateActiveTab((tab) => ({
      ...tab,
      zoom: clampZoom(tab.zoom + ZOOM_STEP),
    }));
  }, [updateActiveTab]);

  const handleZoomOut = useCallback(() => {
    updateActiveTab((tab) => ({
      ...tab,
      zoom: clampZoom(tab.zoom - ZOOM_STEP),
    }));
  }, [updateActiveTab]);

  const handleFitMap = useCallback(() => {
    const layout = computeRadialLayout(doc, true);
    const fit = computeFitViewport(layout, 960, 600, 32);
    updateActiveTab((tab) => ({
      ...tab,
      zoom: fit.zoom,
      viewport: fit.viewport,
    }));
  }, [doc, updateActiveTab]);

  const handleCentreMap = useCallback(() => {
    updateActiveTab((tab) => ({
      ...tab,
      viewport: { x: 0, y: 0 },
    }));
  }, [updateActiveTab]);

  const handleFocusSelected = useCallback(() => {
    const layout = computeRadialLayout(doc, true);
    const target = layout.find((item) => item.node.id === selectedNodeId);
    if (target) {
      updateActiveTab((tab) => ({
        ...tab,
        viewport: { x: -target.x, y: -target.y },
      }));
    }
  }, [doc, selectedNodeId, updateActiveTab]);

  const handleAddChild = useCallback(
    (parentId: string) => {
      const { doc: addedDoc, newNodeId } = addChildNode(
        doc,
        parentId,
        t("ribbon.defaultNodeText"),
      );
      const nudgedDoc = resolveManualCollisions(addedDoc);
      commitDoc(() => nudgedDoc);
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
      const nudgedDoc = resolveManualCollisions(result.doc);
      commitDoc(() => nudgedDoc);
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
      updateActiveTab((tab) => ({
        ...tab,
        selectedNodeId: nodeId,
        selectedNodeIds: new Set([nodeId]),
        editingNodeId: nodeId,
        editDraft: node.text,
      }));
    },
    [doc.nodes, updateActiveTab],
  );

  const handleEditDraftChange = useCallback(
    (value: string) => {
      updateActiveTab((tab) => ({ ...tab, editDraft: value }));
    },
    [updateActiveTab],
  );

  const handleCommitEdit = useCallback(() => {
    if (!editingNodeId) {
      return;
    }
    const targetId = editingNodeId;
    const trimmed = editDraft.trim();
    if (trimmed.length > 0) {
      commitDoc((current) => resolveManualCollisions(editNodeText(current, targetId, trimmed)));
    }
    updateActiveTab((tab) => ({ ...tab, editingNodeId: null }));
  }, [commitDoc, editDraft, editingNodeId, updateActiveTab]);

  const handleCancelEdit = useCallback(() => {
    updateActiveTab((tab) => ({ ...tab, editingNodeId: null }));
  }, [updateActiveTab]);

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

  const handleMoveNodeSubtree = useCallback(
    (nodeId: string, dx: number, dy: number) => {
      commitDoc((current) => moveNodeSubtree(current, nodeId, dx, dy));
    },
    [commitDoc],
  );

  const handleToggleCollapseSelected = useCallback(() => {
    const isCollapsed = doc.view.collapsedNodeIds.includes(selectedNodeId);
    updateViewOnly((current) => setNodeCollapsed(current, selectedNodeId, !isCollapsed));
  }, [doc.view.collapsedNodeIds, selectedNodeId, updateViewOnly]);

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
    commitDoc(() => resolveManualCollisions(result.doc));
    selectSingle(result.newNodeId);
  }, [clipboard, commitDoc, doc, selectSingle, selectedNodeId]);

  const hasOpenModal =
    optionsOpen ||
    crossLinkDialogOpen ||
    reapplyDialogOpen ||
    pendingDelete !== null ||
    pendingCloseTabId !== null;

  useEffect(() => {
    const onWindowKeyDown = (event: KeyboardEvent) => {
      if (hasOpenModal) {
        return;
      }
      const editable = isEditableTarget(event.target);

      if (matchesShortcut(event, getShortcutKeys(shortcuts, "newMap"))) {
        event.preventDefault();
        handleNewMap();
      } else if (matchesShortcut(event, getShortcutKeys(shortcuts, "closeTab"))) {
        event.preventDefault();
        handleRequestCloseTab(activeTab.id);
      } else if (matchesShortcut(event, getShortcutKeys(shortcuts, "previousTab"))) {
        event.preventDefault();
        handleCycleTab(-1);
      } else if (matchesShortcut(event, getShortcutKeys(shortcuts, "nextTab"))) {
        event.preventDefault();
        handleCycleTab(1);
      } else if (matchesShortcut(event, getShortcutKeys(shortcuts, "toggleView"))) {
        event.preventDefault();
        toggleView();
      } else if (matchesShortcut(event, getShortcutKeys(shortcuts, "disconnectBranch"))) {
        event.preventDefault();
        handleDisconnect(selectedNodeId);
      } else if (matchesShortcut(event, getShortcutKeys(shortcuts, "zoomIn"))) {
        event.preventDefault();
        handleZoomIn();
      } else if (matchesShortcut(event, getShortcutKeys(shortcuts, "zoomOut"))) {
        event.preventDefault();
        handleZoomOut();
      } else if (matchesShortcut(event, getShortcutKeys(shortcuts, "fitMap"))) {
        event.preventDefault();
        handleFitMap();
      } else if (!editable && matchesShortcut(event, getShortcutKeys(shortcuts, "undo"))) {
        event.preventDefault();
        handleUndo();
      } else if (!editable && matchesShortcut(event, getShortcutKeys(shortcuts, "redo"))) {
        event.preventDefault();
        handleRedo();
      } else if (!editable && matchesShortcut(event, getShortcutKeys(shortcuts, "copy"))) {
        event.preventDefault();
        handleCopy();
      } else if (!editable && matchesShortcut(event, getShortcutKeys(shortcuts, "cut"))) {
        event.preventDefault();
        handleCut();
      } else if (!editable && matchesShortcut(event, getShortcutKeys(shortcuts, "paste"))) {
        event.preventDefault();
        handlePaste();
      }
    };
    window.addEventListener("keydown", onWindowKeyDown);
    return () => window.removeEventListener("keydown", onWindowKeyDown);
  }, [
    activeTab.id,
    handleCopy,
    handleCut,
    handleCycleTab,
    handleDisconnect,
    handleFitMap,
    handleNewMap,
    handlePaste,
    handleRedo,
    handleRequestCloseTab,
    handleUndo,
    handleZoomIn,
    handleZoomOut,
    hasOpenModal,
    selectedNodeId,
    shortcuts,
    toggleView,
  ]);

  const handleOpenOptions = () => {
    setThresholdDraft(String(deleteConfirmThreshold));
    setThemeDraft(theme);
    setFontDraft(contentFont);
    setTextScaleDraft(String(textScalePercent));
    const draftMap: Record<string, string> = {};
    for (const action of CUSTOMISABLE_SHORTCUT_ACTIONS) {
      draftMap[action] = getShortcutKeys(shortcuts, action);
    }
    setShortcutDrafts(draftMap);
    setShortcutConflict(null);
    setOptionsOpen(true);
  };

  const handleShortcutDraftChange = (action: ShortcutAction, rawValue: string) => {
    const nextDrafts = { ...shortcutDrafts, [action]: rawValue };
    setShortcutDrafts(nextDrafts);

    const candidateBindings = shortcuts.map((binding) =>
      binding.action in nextDrafts
        ? { ...binding, keys: nextDrafts[binding.action] }
        : binding,
    );

    const conflict = findShortcutConflict(candidateBindings, action, rawValue);
    if (conflict) {
      setShortcutConflict(conflict);
      return;
    }

    // Re-check all customisable drafts to clear resolved conflicts cleanly.
    let remainingConflict: ShortcutConflict | null = null;
    for (const customAction of CUSTOMISABLE_SHORTCUT_ACTIONS) {
      const check = findShortcutConflict(
        candidateBindings,
        customAction,
        nextDrafts[customAction] ?? getShortcutKeys(shortcuts, customAction),
      );
      if (check) {
        remainingConflict = check;
        break;
      }
    }
    setShortcutConflict(remainingConflict);
  };

  const handleSaveOptions = () => {
    if (shortcutConflict) {
      return;
    }
    const parsedThreshold = Number.parseInt(thresholdDraft, 10);
    if (!Number.isNaN(parsedThreshold) && parsedThreshold >= 0) {
      setDeleteConfirmThreshold(parsedThreshold);
    }
    setTheme(themeDraft);
    setContentFont(fontDraft);
    const parsedScale = Number.parseInt(textScaleDraft, 10);
    if (!Number.isNaN(parsedScale) && parsedScale >= 100 && parsedScale <= 200) {
      setTextScalePercent(parsedScale);
    }
    setShortcuts((prev) =>
      prev.map((binding) =>
        binding.action in shortcutDrafts && shortcutDrafts[binding.action].trim().length > 0
          ? { ...binding, keys: normaliseShortcutKeys(shortcutDrafts[binding.action]) }
          : binding,
      ),
    );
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

  const handleConfirmReapplyLayout = () => {
    commitDoc((current) => reapplyAutomaticLayout(current));
    setReapplyDialogOpen(false);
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
  const isSelectedCollapsed = doc.view.collapsedNodeIds.includes(selectedNodeId);
  const selectedHasChildren = doc.edges.some(
    (e) => e.type === "child" && e.source === selectedNodeId,
  );
  const crossLinks = doc.edges.filter((e): e is CrossLinkEdge => e.type === "cross-link");
  const candidateTargets = doc.nodes.filter((n) => n.id !== selectedNodeId);
  const zoomPercent = Math.round(zoom * 100);

  const isOverlayInspector = windowWidth < 1500;
  const isCompact = windowWidth < 1200;

  const ribbonSections: { id: RibbonSection; label: string }[] = [
    { id: "file", label: t("ribbon.tabFile") },
    { id: "home", label: t("ribbon.tabHome") },
    { id: "insert", label: t("ribbon.tabInsert") },
    { id: "view", label: t("ribbon.tabView") },
    { id: "export", label: t("ribbon.tabExport") },
  ];

  const shellStyle = {
    "--content-font": `"${contentFont}", "${FALLBACK_FONT}", sans-serif`,
    "--text-scale": String(textScalePercent / 100),
  } as CSSProperties;

  return (
    <div
      className="essaymap-shell"
      data-theme={theme}
      data-font={contentFont}
      style={shellStyle}
    >
      <header aria-label={t("a11y.ribbonLabel")} className="essaymap-header">
        <div className="essaymap-header-top">
          <h1 className="essaymap-title">{t("ribbon.appTitle")}</h1>
          <div
            role="tablist"
            aria-label={t("ribbon.sectionsLabel")}
            className="essaymap-ribbon-tabs"
          >
            {ribbonSections.map((section) => (
              <button
                key={section.id}
                type="button"
                role="tab"
                aria-selected={activeRibbonTab === section.id}
                className={`ribbon-section-tab${
                  activeRibbonTab === section.id ? " is-active" : ""
                }`}
                onClick={() => setActiveRibbonTab(section.id)}
              >
                {section.label}
              </button>
            ))}
          </div>
        </div>

        <div
          role="toolbar"
          aria-label={t("a11y.ribbonLabel")}
          data-active-section={activeRibbonTab}
          className="essaymap-ribbon"
        >
          <button
            type="button"
            data-ribbon-group="file"
            title={`${t("ribbon.newMap")} (${getShortcutKeys(shortcuts, "newMap")})`}
            onClick={handleNewMap}
          >
            {t("ribbon.newMap")}
          </button>
          <button
            type="button"
            data-ribbon-group="home"
            title={`${t("ribbon.addChild")} (Tab)`}
            onClick={() => handleAddChild(selectedNodeId)}
          >
            {t("ribbon.addChild")}
          </button>
          <button
            type="button"
            data-ribbon-group="home"
            title={`${t("ribbon.addSibling")} (Enter)`}
            onClick={() => handleAddSibling(selectedNodeId)}
          >
            {t("ribbon.addSibling")}
          </button>
          <button
            type="button"
            data-ribbon-group="home"
            title={`${t("ribbon.disconnectBranch")} (${getShortcutKeys(
              shortcuts,
              "disconnectBranch",
            )})`}
            onClick={() => handleDisconnect(selectedNodeId)}
          >
            {t("ribbon.disconnectBranch")}
          </button>
          {isSelectedDetachedRoot && (
            <button
              type="button"
              data-ribbon-group="home"
              title={t("ribbon.reconnectBranch")}
              onClick={() => handleReconnect(selectedNodeId)}
            >
              {t("ribbon.reconnectBranch")}
            </button>
          )}
          <button
            type="button"
            data-ribbon-group="view"
            title={isSelectedCollapsed ? t("ribbon.expandBranch") : t("ribbon.collapseBranch")}
            onClick={handleToggleCollapseSelected}
            disabled={!selectedHasChildren && !isSelectedCollapsed}
          >
            {isSelectedCollapsed ? t("ribbon.expandBranch") : t("ribbon.collapseBranch")}
          </button>
          <button
            type="button"
            data-ribbon-group="view"
            title={t("ribbon.autoLayout")}
            onClick={() => setReapplyDialogOpen(true)}
          >
            {t("ribbon.autoLayout")}
          </button>
          <button
            type="button"
            data-ribbon-group="view"
            title={`${t("ribbon.zoomIn")} (${getShortcutKeys(shortcuts, "zoomIn")})`}
            onClick={handleZoomIn}
          >
            {t("ribbon.zoomIn")}
          </button>
          <button
            type="button"
            data-ribbon-group="view"
            title={`${t("ribbon.zoomOut")} (${getShortcutKeys(shortcuts, "zoomOut")})`}
            onClick={handleZoomOut}
          >
            {t("ribbon.zoomOut")}
          </button>
          <button
            type="button"
            data-ribbon-group="view"
            title={`${t("ribbon.fitMap")} (${getShortcutKeys(shortcuts, "fitMap")})`}
            onClick={handleFitMap}
          >
            {t("ribbon.fitMap")}
          </button>
          <button
            type="button"
            data-ribbon-group="view"
            title={t("ribbon.focusSelected")}
            onClick={handleFocusSelected}
          >
            {t("ribbon.focusSelected")}
          </button>
          <button
            type="button"
            data-ribbon-group="view"
            title={t("ribbon.centreMap")}
            onClick={handleCentreMap}
          >
            {t("ribbon.centreMap")}
          </button>
          <button
            type="button"
            data-ribbon-group="insert"
            title={t("inspector.addCrossLink")}
            onClick={handleOpenCrossLinkDialog}
            disabled={candidateTargets.length === 0}
          >
            {t("inspector.addCrossLink")}
          </button>
          <button
            type="button"
            data-ribbon-group="home"
            title={`${t("ribbon.undo")} (${getShortcutKeys(shortcuts, "undo")})`}
            onClick={handleUndo}
            disabled={activeTab.history.past.length === 0}
          >
            {t("ribbon.undo")}
          </button>
          <button
            type="button"
            data-ribbon-group="home"
            title={`${t("ribbon.redo")} (${getShortcutKeys(shortcuts, "redo")})`}
            onClick={handleRedo}
            disabled={activeTab.history.future.length === 0}
          >
            {t("ribbon.redo")}
          </button>
          <button
            type="button"
            data-ribbon-group="view"
            title={`${t("ribbon.toggleView")} (${getShortcutKeys(shortcuts, "toggleView")})`}
            onClick={toggleView}
          >
            {t("ribbon.toggleView")}
          </button>
          <button
            type="button"
            data-ribbon-group="view"
            aria-expanded={inspectorOpen}
            title={t("ribbon.toggleInspector")}
            onClick={() => setInspectorOpen((open) => !open)}
          >
            {t("ribbon.toggleInspector")}
          </button>
          <button
            type="button"
            data-ribbon-group="export"
            title={t("ribbon.exportDocx")}
            onClick={() => void handleExportDocx()}
          >
            {t("ribbon.exportDocx")}
          </button>
          <button
            type="button"
            data-ribbon-group="file"
            title={t("ribbon.options")}
            onClick={handleOpenOptions}
          >
            {t("ribbon.options")}
          </button>
          {isCompact && (
            <button
              type="button"
              aria-expanded={overflowOpen}
              title={t("ribbon.moreCommands")}
              onClick={() => setOverflowOpen((open) => !open)}
            >
              {t("ribbon.moreCommands")}
            </button>
          )}
        </div>

        {isCompact && overflowOpen && (
          <div
            role="region"
            aria-label={t("ribbon.moreCommands")}
            className="ribbon-overflow-menu"
          >
            <button
              type="button"
              onClick={() => {
                setOverflowOpen(false);
                handleRequestCloseTab(activeTab.id);
              }}
            >
              {t("tabs.closeTab")}
            </button>
          </div>
        )}
      </header>

      <div
        className={`essaymap-body${inspectorOpen ? "" : " is-inspector-hidden"}${
          isCompact ? " is-compact" : ""
        }`}
      >
        <nav
          aria-label={t("tabs.openMapsLabel")}
          data-compact={isCompact ? "true" : "false"}
          className="essaymap-tabs"
        >
          <div
            role="tablist"
            aria-label={t("tabs.openMapsLabel")}
            aria-orientation="vertical"
            className="map-tab-list"
          >
            {tabs.map((tab) => {
              const title = getTabTitle(tab);
              const isDirty = tab.history.present !== tab.savedDoc;
              const isSelected = tab.id === activeTab.id;
              return (
                <button
                  key={tab.id}
                  type="button"
                  role="tab"
                  aria-selected={isSelected}
                  aria-label={isDirty ? `${title} (${t("tabs.unsavedIndicator")})` : title}
                  data-unsaved={isDirty ? "true" : "false"}
                  title={title}
                  className={`map-tab-button${isSelected ? " is-selected" : ""}`}
                  onClick={() => setActiveTabId(tab.id)}
                >
                  <span aria-hidden="true" className="map-tab-icon">
                    {title.charAt(0).toUpperCase()}
                  </span>
                  {!isCompact && <span className="map-tab-title">{title}</span>}
                  {isDirty && (
                    <span aria-hidden="true" className="map-tab-unsaved-dot">
                      •
                    </span>
                  )}
                </button>
              );
            })}
          </div>
          <button type="button" className="map-library-button">
            {t("tabs.mapLibrary")}
          </button>
        </nav>

        <main aria-label={t("a11y.workspaceLabel")} className="essaymap-workspace">
          {viewMode === "map" ? (
            <MapView
              doc={doc}
              zoom={zoom}
              viewport={viewport}
              selectedNodeId={selectedNodeId}
              selectedNodeIds={selectedNodeIds}
              editingNodeId={editingNodeId}
              editDraft={editDraft}
              focusRestoreTick={focusRestoreTick}
              onSelectNode={handleSelectNode}
              onStartEdit={handleStartEdit}
              onEditDraftChange={handleEditDraftChange}
              onCommitEdit={handleCommitEdit}
              onCancelEdit={handleCancelEdit}
              onAddChild={handleAddChild}
              onAddSibling={handleAddSibling}
              onReorderSibling={handleReorderSibling}
              onRequestDeleteSubtree={handleRequestDeleteSubtree}
              onDeleteNodeOnly={handleDeleteNodeOnly}
              onMoveNodeSubtree={handleMoveNodeSubtree}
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
              onEditDraftChange={handleEditDraftChange}
              onCommitEdit={handleCommitEdit}
              onCancelEdit={handleCancelEdit}
              onAddChild={handleAddChild}
              onAddSibling={handleAddSibling}
              onIndentNode={handleIndentNode}
              onOutdentNode={handleOutdentNode}
              onReorderSibling={handleReorderSibling}
              onRequestDeleteSubtree={handleRequestDeleteSubtree}
              onDeleteNodeOnly={handleDeleteNodeOnly}
            />
          )}
        </main>

        {inspectorOpen && (
          <aside
            aria-label={t("inspector.panelTitle")}
            data-inspector-mode={isOverlayInspector ? "overlay" : "docked"}
            className={`essaymap-inspector${isOverlayInspector ? " is-overlay" : ""}`}
          >
            <h2>{t("inspector.panelTitle")}</h2>
            {selectedNode && (
              <>
                <label className="inspector-field">
                  <span>{t("inspector.selectedTitle")}</span>
                  <input
                    type="text"
                    value={selectedNode.text}
                    onChange={(e) =>
                      commitDoc((current) =>
                        editNodeText(current, selectedNode.id, e.target.value),
                      )
                    }
                  />
                </label>

                <label className="inspector-field">
                  <span>{t("inspector.notes")}</span>
                  <textarea
                    rows={4}
                    value={selectedNode.note ?? ""}
                    onChange={(e) =>
                      commitDoc((current) =>
                        editNodeNote(current, selectedNode.id, e.target.value),
                      )
                    }
                  />
                </label>
              </>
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
        )}
      </div>

      <footer aria-label={t("a11y.statusBarLabel")} className="essaymap-statusbar">
        <span role="status" aria-live="polite">
          {statusMessage}
        </span>
        <span>{t("statusBar.nodeCount", { count: doc.nodes.length })}</span>
        <span>{t("statusBar.zoomLevel", { percent: zoomPercent })}</span>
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

      {pendingCloseTabId && (
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="close-tab-dialog-title"
          className="modal-backdrop"
        >
          <div className="modal-card">
            <h2 id="close-tab-dialog-title">{t("dialogs.unsavedChangesTitle")}</h2>
            <p>{t("dialogs.unsavedChangesConfirm")}</p>
            <div className="modal-actions">
              <button
                type="button"
                onClick={() => {
                  setPendingCloseTabId(null);
                  restoreWorkspaceFocus();
                }}
              >
                {t("dialogs.cancel")}
              </button>
              <button
                type="button"
                onClick={() => {
                  const id = pendingCloseTabId;
                  setPendingCloseTabId(null);
                  closeTabImmediately(id);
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
          <div className="modal-card modal-card-wide">
            <h2 id="options-dialog-title">{t("options.title")}</h2>

            <label className="inspector-field">
              <span>{t("options.themeLabel")}</span>
              <select
                value={themeDraft}
                onChange={(e) => setThemeDraft(e.target.value as ThemeMode)}
              >
                <option value="light">{t("options.themeLight")}</option>
                <option value="dark">{t("options.themeDark")}</option>
                <option value="high-contrast">{t("options.themeHighContrast")}</option>
              </select>
            </label>

            <label className="inspector-field">
              <span>{t("options.fontLabel")}</span>
              <select value={fontDraft} onChange={(e) => setFontDraft(e.target.value)}>
                <option value="Segoe UI">Segoe UI</option>
                <option value="OpenDyslexic">OpenDyslexic</option>
              </select>
            </label>

            <label className="inspector-field">
              <span>{t("options.textSizeLabel")}</span>
              <select value={textScaleDraft} onChange={(e) => setTextScaleDraft(e.target.value)}>
                <option value="100">100%</option>
                <option value="125">125%</option>
                <option value="150">150%</option>
                <option value="175">175%</option>
                <option value="200">200%</option>
              </select>
            </label>

            <label className="inspector-field">
              <span>{t("options.deleteThresholdLabel")}</span>
              <input
                type="number"
                min={0}
                value={thresholdDraft}
                onChange={(e) => setThresholdDraft(e.target.value)}
              />
            </label>

            <fieldset className="shortcut-customiser">
              <legend>{t("options.customiseShortcuts")}</legend>
              {CUSTOMISABLE_SHORTCUT_ACTIONS.map((action) => {
                const binding = shortcuts.find((b) => b.action === action);
                if (!binding) {
                  return null;
                }
                return (
                  <label key={action} className="shortcut-row">
                    <span>{t("options.shortcutFor", { action: binding.label })}</span>
                    <input
                      type="text"
                      value={shortcutDrafts[action] ?? binding.keys}
                      onChange={(e) => handleShortcutDraftChange(action, e.target.value)}
                    />
                  </label>
                );
              })}
              {shortcutConflict && (
                <div role="alert" className="shortcut-conflict-alert">
                  {shortcutConflict.message}
                </div>
              )}
            </fieldset>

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
              <button type="button" onClick={handleSaveOptions} disabled={shortcutConflict !== null}>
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

      {reapplyDialogOpen && (
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="reapply-layout-dialog-title"
          className="modal-backdrop"
        >
          <div className="modal-card">
            <h2 id="reapply-layout-dialog-title">{t("dialogs.reapplyLayoutTitle")}</h2>
            <p>{t("dialogs.reapplyLayoutConfirm")}</p>
            <div className="modal-actions">
              <button
                type="button"
                onClick={() => {
                  setReapplyDialogOpen(false);
                  restoreWorkspaceFocus();
                }}
              >
                {t("dialogs.cancel")}
              </button>
              <button type="button" onClick={handleConfirmReapplyLayout}>
                {t("dialogs.confirm")}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

export default App;
