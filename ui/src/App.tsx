import { useCallback, useEffect, useRef, useState, type ChangeEvent, type CSSProperties, type ReactNode } from "react";
import { AboutLicencesModal } from "./components/AboutLicencesModal";
import { ExportModal } from "./components/ExportModal";
import { FindReplaceBar } from "./components/FindReplaceBar";
import { ImageLightboxModal } from "./components/ImageLightboxModal";
import { ImportModal } from "./components/ImportModal";
import { MapLibraryModal } from "./components/MapLibraryModal";
import { MapView } from "./components/MapView";
import { OutlineView } from "./components/OutlineView";
import { VersionHistoryModal } from "./components/VersionHistoryModal";
import { t } from "./i18n";
import { registerLaunchQueueHandler } from "./pwa/fileIO";
import {
  defaultIpc,
  type EssayMapIpc,
  type ExportDocxPayload,
  type ExportDocxResult,
  type ExportPngPayload,
  type ExportStructuredPayload,
  type LibraryEntry,
  type LibraryListing,
  type LibrarySearchResult,
  type RecoveryItem,
  type VersionSummary,
} from "./ipc/client";
import {
  addChildNode,
  addCrossLink,
  addNodeAttachment,
  addNodeLink,
  addNodeTag,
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
  editNodeNoteRichText,
  editNodeText,
  moveNodeSubtree,
  pasteBranch,
  promoteNode,
  reapplyAutomaticLayout,
  reconnectBranch,
  removeNodeAttachment,
  removeNodeLink,
  removeNodeTag,
  reorderSibling,
  resolveManualCollisions,
  sanitiseDocumentForSerialization,
  setNodeCollapsed,
  setNodeIcon,
  updateNodeStyle,
  type ClipboardBranchModel,
  type CrossLinkEdge,
  type MapDocumentModel,
  type NodeAttachmentModel,
  type NodeShapeModel,
  type Position,
  type RichTextSpanModel,
  type TextAlignmentModel,
} from "./state/mapState";
import {
  CURATED_ICONS,
  MAX_ATTACHMENT_BYTES,
  MAX_NODE_FONT_SIZE,
  MIN_NODE_FONT_SIZE,
  sanitiseAttachmentFilename,
  validateExternalUrl,
} from "./state/richContent";
import { findInDocument, replaceInDocument } from "./state/search";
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
  autosaveDelayMs?: number;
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

function detectSystemTheme(): ThemeMode {
  if (
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-color-scheme: dark)").matches
  ) {
    return "dark";
  }
  return "light";
}

function uint8ArrayToBase64(bytes: Uint8Array): string {
  let binary = "";
  for (let i = 0; i < bytes.length; i += 1) {
    binary += String.fromCharCode(bytes[i]);
  }
  return typeof btoa === "function" ? btoa(binary) : "";
}

function loadStoredPreferences(): StoredPreferences {
  const defaults: StoredPreferences = {
    theme: detectSystemTheme(),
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
  return createTabFromDocument(id, createInitialEssayMap(title));
}

function createTabFromDocument(id: string, initialDoc: MapDocumentModel): OpenMapTab {
  return {
    id,
    history: {
      past: [],
      present: initialDoc,
      future: [],
    },
    savedDoc: initialDoc,
    viewMode: "map",
    zoom: initialDoc.view?.zoom ?? 1.0,
    viewport: initialDoc.view?.viewport ?? { x: 0, y: 0 },
    selectedNodeId: initialDoc.rootNodeId,
    selectedNodeIds: new Set([initialDoc.rootNodeId]),
    editingNodeId: null,
    editDraft: "",
  };
}

function parseDocumentJson(raw: string): MapDocumentModel | null {
  try {
    const parsed = JSON.parse(raw) as Partial<MapDocumentModel>;
    if (!parsed || !Array.isArray(parsed.nodes) || !parsed.rootNodeId) {
      return null;
    }
    return {
      format: "essaymap",
      version: 1,
      rootNodeId: parsed.rootNodeId,
      detachedRootIds: Array.isArray(parsed.detachedRootIds) ? parsed.detachedRootIds : [],
      nodes: parsed.nodes,
      edges: Array.isArray(parsed.edges) ? parsed.edges : [],
      view: parsed.view ?? {
        zoom: 1.0,
        viewport: { x: 0, y: 0 },
        collapsedNodeIds: [],
      },
    };
  } catch {
    return null;
  }
}

function getTabTitle(tab: OpenMapTab): string {
  const root = tab.history.present.nodes.find((n) => n.id === tab.history.present.rootNodeId);
  return root?.text.trim() ? root.text : t("ribbon.defaultEssayTitle");
}

export function App({ ipc = defaultIpc, autosaveDelayMs = 2000 }: AppProps = {}) {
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

  // M5 Node Inspector rich content drafts & Image Lightbox state.
  const [noteFormatDraft, setNoteFormatDraft] = useState<{
    bold: boolean;
    italic: boolean;
    underline: boolean;
  }>({ bold: false, italic: false, underline: false });
  const [linkUrlDraft, setLinkUrlDraft] = useState<string>("");
  const [linkLabelDraft, setLinkLabelDraft] = useState<string>("");
  const [tagDraft, setTagDraft] = useState<string>("");
  const [imageAltDraft, setImageAltDraft] = useState<string>("");
  const [fontSizeDraft, setFontSizeDraft] = useState<string>("16");
  const [inspectorAlert, setInspectorAlert] = useState<string | null>(null);
  const [lightboxAttachment, setLightboxAttachment] = useState<NodeAttachmentModel | null>(null);
  const lightboxTriggerRef = useRef<HTMLButtonElement | null>(null);
  const nextAttachmentIdRef = useRef<number>(1);
  const attachmentBytesRef = useRef<Record<string, string>>({});

  // M6 Live Autosave, Crash Recovery, Version History, Map Library & Find/Replace state.
  const lastFailedSaveDocRef = useRef<MapDocumentModel | null>(null);
  const [externalConflict, setExternalConflict] = useState<{
    docId: string;
    externalDocumentJson?: string;
  } | null>(null);
  const [pendingRecoveries, setPendingRecoveries] = useState<RecoveryItem[]>([]);
  const [versionHistoryOpen, setVersionHistoryOpen] = useState<boolean>(false);
  const [versionsList, setVersionsList] = useState<VersionSummary[]>([]);
  const [libraryOpen, setLibraryOpen] = useState<boolean>(false);
  const [libraryListing, setLibraryListing] = useState<LibraryListing>({
    defaultFolder: "Documents\\EssayMap",
    customFolders: [],
    maps: [],
    recents: [],
  });
  const [librarySearchResults, setLibrarySearchResults] = useState<LibrarySearchResult[]>([]);
  const [findOpen, setFindOpen] = useState<boolean>(false);
  const [findQuery, setFindQuery] = useState<string>("");
  const [replaceDraft, setReplaceDraft] = useState<string>("");
  const [activeMatchIdx, setActiveMatchIdx] = useState<number>(0);

  // M7 Export & Import modal visibility.
  const [exportModalOpen, setExportModalOpen] = useState<boolean>(false);
  const [importModalOpen, setImportModalOpen] = useState<boolean>(false);
  const [aboutModalOpen, setAboutModalOpen] = useState<boolean>(false);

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
      const nudgedDoc = resolveManualCollisions(addedDoc, textScalePercent / 100);
      commitDoc(() => nudgedDoc);
      selectSingle(newNodeId);
    },
    [commitDoc, doc, selectSingle, textScalePercent],
  );

  const handleAddSibling = useCallback(
    (targetId: string) => {
      const result = addSiblingNode(doc, targetId, t("ribbon.defaultNodeText"));
      if (!result) {
        return;
      }
      const nudgedDoc = resolveManualCollisions(result.doc, textScalePercent / 100);
      commitDoc(() => nudgedDoc);
      selectSingle(result.newNodeId);
    },
    [commitDoc, doc, selectSingle, textScalePercent],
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

  const handleStartEditWithChar = useCallback(
    (nodeId: string, initialChar: string) => {
      const node = doc.nodes.find((n) => n.id === nodeId);
      if (!node) {
        return;
      }
      updateActiveTab((tab) => ({
        ...tab,
        selectedNodeId: nodeId,
        selectedNodeIds: new Set([nodeId]),
        editingNodeId: nodeId,
        editDraft: initialChar,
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
      commitDoc((current) =>
        resolveManualCollisions(editNodeText(current, targetId, trimmed), textScalePercent / 100),
      );
    }
    updateActiveTab((tab) => ({ ...tab, editingNodeId: null }));
  }, [commitDoc, editDraft, editingNodeId, textScalePercent, updateActiveTab]);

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
      commitDoc((current) => moveNodeSubtree(current, nodeId, dx, dy, textScalePercent / 100));
    },
    [commitDoc, textScalePercent],
  );

  const handlePanViewport = useCallback(
    (dx: number, dy: number) => {
      updateActiveTab((tab) => ({
        ...tab,
        viewport: { x: tab.viewport.x + dx, y: tab.viewport.y + dy },
      }));
    },
    [updateActiveTab],
  );

  const handleSetNodeCollapsed = useCallback(
    (nodeId: string, collapsed: boolean) => {
      updateViewOnly((current) => setNodeCollapsed(current, nodeId, collapsed));
    },
    [updateViewOnly],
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
    pendingCloseTabId !== null ||
    lightboxAttachment !== null ||
    externalConflict !== null ||
    pendingRecoveries.length > 0 ||
    versionHistoryOpen ||
    libraryOpen ||
    exportModalOpen ||
    importModalOpen ||
    aboutModalOpen;

  // M6: Check for pending crash recovery sessions on mount.
  useEffect(() => {
    let active = true;
    if (ipc.listRecoveries) {
      void ipc.listRecoveries().then((items) => {
        if (active && items.length > 0) {
          setPendingRecoveries(items);
        }
      });
    }
    return () => {
      active = false;
    };
  }, [ipc]);

  // M6: Debounced live autosave whenever the active tab has uncommitted edits.
  useEffect(() => {
    if (!ipc.autosaveMap || externalConflict) {
      return;
    }
    if (doc === activeTab.savedDoc || doc === lastFailedSaveDocRef.current) {
      return;
    }

    setStatusMessage(t("statusBar.saving"));
    const tabId = activeTab.id;
    const targetDoc = doc;
    const title = getTabTitle(activeTab);

    const timer = window.setTimeout(() => {
      void ipc
        .autosaveMap?.({
          docId: tabId,
          title,
          documentJson: JSON.stringify(sanitiseDocumentForSerialization(targetDoc)),
        })
        .then((result) => {
          if (!result) {
            return;
          }
          if (result.status === "saved") {
            lastFailedSaveDocRef.current = null;
            setTabs((prev) =>
              prev.map((tab) =>
                tab.id === tabId && tab.history.present === targetDoc
                  ? { ...tab, savedDoc: targetDoc }
                  : tab,
              ),
            );
            setStatusMessage(t("statusBar.saved"));
          } else if (result.status === "failed") {
            lastFailedSaveDocRef.current = targetDoc;
            setStatusMessage(t("statusBar.saveFailed"));
          } else if (result.status === "external-modification") {
            lastFailedSaveDocRef.current = targetDoc;
            setStatusMessage(t("statusBar.saveFailed"));
            setExternalConflict({
              docId: tabId,
              externalDocumentJson: result.externalDocumentJson,
            });
          }
        });
    }, autosaveDelayMs);

    return () => window.clearTimeout(timer);
  }, [activeTab, autosaveDelayMs, doc, externalConflict, ipc]);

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
      } else if (matchesShortcut(event, getShortcutKeys(shortcuts, "find"))) {
        event.preventDefault();
        setFindOpen(true);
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
      documentJson: JSON.stringify(sanitiseDocumentForSerialization(doc)),
      applyMapFont: false,
      level4Mode: "multilevelList",
      assetsBase64: { ...attachmentBytesRef.current },
    });
    setStatusMessage(result.message);
  }, [doc, ipc]);

  const handleExportDocxWithOptions = useCallback(
    async (
      options: Omit<ExportDocxPayload, "title" | "documentJson">,
    ): Promise<ExportDocxResult> => {
      const rootNode = doc.nodes.find((n) => n.id === doc.rootNodeId);
      const title = rootNode?.text ?? t("ribbon.defaultEssayTitle");
      const res = await ipc.exportDocx({
        title,
        documentJson: JSON.stringify(sanitiseDocumentForSerialization(doc)),
        assetsBase64: { ...attachmentBytesRef.current },
        ...options,
      });
      setStatusMessage(res.message);
      return res;
    },
    [doc, ipc],
  );

  const handleExportStructured = useCallback(
    async (
      options: Omit<ExportStructuredPayload, "title" | "documentJson">,
    ): Promise<ExportDocxResult> => {
      const rootNode = doc.nodes.find((n) => n.id === doc.rootNodeId);
      const title = rootNode?.text ?? t("ribbon.defaultEssayTitle");
      const res = ipc.exportStructured
        ? await ipc.exportStructured({
            title,
            documentJson: JSON.stringify(sanitiseDocumentForSerialization(doc)),
            ...options,
          })
        : {
            success: true,
            message: `Exported ${title}.${options.format === "markdown" ? "md" : "opml"} successfully.`,
            warnings: [],
          };
      setStatusMessage(res.message);
      return res;
    },
    [doc, ipc],
  );

  const handleExportPng = useCallback(
    async (
      options: Omit<ExportPngPayload, "title" | "documentJson">,
    ): Promise<ExportDocxResult> => {
      const rootNode = doc.nodes.find((n) => n.id === doc.rootNodeId);
      const title = rootNode?.text ?? t("ribbon.defaultEssayTitle");
      const res = ipc.exportPng
        ? await ipc.exportPng({
            title,
            documentJson: JSON.stringify(sanitiseDocumentForSerialization(doc)),
            ...options,
          })
        : {
            success: true,
            message: `Exported ${title}.png (${options.scale}×) successfully.`,
            warnings: [],
          };
      setStatusMessage(res.message);
      return res;
    },
    [doc, ipc],
  );

  const selectedNode = doc.nodes.find((n) => n.id === selectedNodeId);
  const selectedNodeFontSize = selectedNode?.style?.fontSize;

  useEffect(() => {
    const firstSpan = selectedNode?.noteRichText?.[0];
    setNoteFormatDraft({
      bold: Boolean(firstSpan?.bold),
      italic: Boolean(firstSpan?.italic),
      underline: Boolean(firstSpan?.underline),
    });
    setInspectorAlert(null);
  }, [activeTab.id, selectedNodeId]);

  useEffect(() => {
    setFontSizeDraft(String(selectedNodeFontSize ?? 16));
  }, [activeTab.id, selectedNodeId, selectedNodeFontSize]);

  const handleToggleNoteFormat = (key: "bold" | "italic" | "underline") => {
    if (!selectedNode) {
      return;
    }
    const nextFormat = { ...noteFormatDraft, [key]: !noteFormatDraft[key] };
    setNoteFormatDraft(nextFormat);
    if (selectedNode.note && selectedNode.note.length > 0) {
      commitDoc((current) =>
        editNodeNoteRichText(current, selectedNode.id, selectedNode.note ?? "", nextFormat),
      );
    }
  };

  const handleNoteChange = (value: string) => {
    if (!selectedNode) {
      return;
    }
    commitDoc((current) =>
      editNodeNoteRichText(current, selectedNode.id, value, noteFormatDraft),
    );
  };

  const handleAddHyperlink = () => {
    if (!selectedNode) {
      return;
    }
    const check = validateExternalUrl(linkUrlDraft);
    if (!check.valid) {
      setInspectorAlert(t("errors.unsafeUrl"));
      return;
    }
    setInspectorAlert(null);
    commitDoc((current) => addNodeLink(current, selectedNode.id, check.normalised, linkLabelDraft));
    setLinkUrlDraft("");
    setLinkLabelDraft("");
  };

  const handleFontSizeDraftChange = (value: string) => {
    setFontSizeDraft(value);
    if (!selectedNode) {
      return;
    }
    const parsed = Number.parseFloat(value);
    if (!Number.isNaN(parsed) && parsed >= MIN_NODE_FONT_SIZE && parsed <= MAX_NODE_FONT_SIZE) {
      commitDoc((current) => updateNodeStyle(current, selectedNode.id, { fontSize: parsed }));
    }
  };

  const handleAddTag = () => {
    if (!selectedNode) {
      return;
    }
    const trimmed = tagDraft.trim();
    if (!trimmed) {
      return;
    }
    commitDoc((current) => addNodeTag(current, selectedNode.id, trimmed));
    setTagDraft("");
  };

  const handleAttachFile = (event: ChangeEvent<HTMLInputElement>) => {
    if (!selectedNode) {
      return;
    }
    const file = event.target.files?.[0];
    if (!file) {
      return;
    }
    if (file.size > MAX_ATTACHMENT_BYTES) {
      setInspectorAlert(t("errors.attachmentTooLarge"));
      event.target.value = "";
      return;
    }
    setInspectorAlert(null);
    const safeName = sanitiseAttachmentFilename(file.name);
    const attId = `att_${nextAttachmentIdRef.current++}`;
    const ext = safeName.includes(".")
      ? safeName.slice(safeName.lastIndexOf(".") + 1).replace(/[^A-Za-z0-9_-]/g, "").toLowerCase()
      : "";
    const assetPath = ext ? `assets/${attId}.${ext}` : `assets/${attId}`;
    const isImage = file.type.startsWith("image/");
    const previewUrl = isImage
      ? typeof URL !== "undefined" && typeof URL.createObjectURL === "function"
        ? URL.createObjectURL(file)
        : "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
      : undefined;

    if (typeof file.arrayBuffer === "function") {
      void file.arrayBuffer().then((buf) => {
        attachmentBytesRef.current[assetPath] = uint8ArrayToBase64(new Uint8Array(buf));
      });
    } else if (typeof FileReader !== "undefined") {
      const reader = new FileReader();
      reader.onload = () => {
        if (typeof reader.result === "string") {
          const comma = reader.result.indexOf(",");
          attachmentBytesRef.current[assetPath] =
            comma >= 0 ? reader.result.slice(comma + 1) : reader.result;
        }
      };
      reader.readAsDataURL(file);
    }

    const attachment: NodeAttachmentModel = {
      id: attId,
      kind: isImage ? "image" : "file",
      filename: safeName,
      assetPath,
      mimeType: file.type || "application/octet-stream",
      sizeBytes: file.size,
      ...(imageAltDraft.trim() ? { altText: imageAltDraft.trim() } : {}),
      ...(previewUrl ? { previewUrl } : {}),
    };
    commitDoc((current) => addNodeAttachment(current, selectedNode.id, attachment));
    setImageAltDraft("");
    event.target.value = "";
  };

  const handleOpenLightbox = (
    attachment: NodeAttachmentModel,
    trigger: HTMLButtonElement,
  ) => {
    lightboxTriggerRef.current = trigger;
    setLightboxAttachment(attachment);
  };

  const handleCloseLightbox = useCallback(() => {
    setLightboxAttachment(null);
    lightboxTriggerRef.current?.focus();
  }, []);

  const openDocumentInNewTab = useCallback((loadedDoc: MapDocumentModel) => {
    const newId = `tab_${nextTabIdRef.current++}`;
    const newTab = createTabFromDocument(newId, loadedDoc);
    setTabs((prev) => [...prev, newTab]);
    setActiveTabId(newId);
  }, []);

  const handleSavePackage = useCallback(async () => {
    if (!ipc.savePackage) {
      setStatusMessage(t("statusBar.saved"));
      return;
    }
    const rootNode = doc.nodes.find((n) => n.id === doc.rootNodeId);
    const title = rootNode?.text ?? t("ribbon.defaultEssayTitle");
    const res = await ipc.savePackage({
      docId: activeTab.id,
      title,
      documentJson: JSON.stringify(sanitiseDocumentForSerialization(doc)),
      assetsBase64: { ...attachmentBytesRef.current },
    });
    setStatusMessage(res.message);
  }, [activeTab.id, doc, ipc]);

  const handleOpenPackage = useCallback(async () => {
    if (!ipc.openPackage) {
      return;
    }
    try {
      const opened = await ipc.openPackage();
      if (!opened) {
        return;
      }
      if (opened.assetsBase64) {
        Object.assign(attachmentBytesRef.current, opened.assetsBase64);
      }
      const parsed = JSON.parse(opened.documentJson) as MapDocumentModel;
      const hydrated: MapDocumentModel = {
        ...parsed,
        nodes: parsed.nodes.map((node) => ({
          ...node,
          attachments: node.attachments?.map((att) => {
            const b64 = opened.assetsBase64?.[att.assetPath];
            return att.kind === "image" && b64
              ? { ...att, previewUrl: `data:${att.mimeType};base64,${b64}` }
              : att;
          }),
        })),
      };
      openDocumentInNewTab(hydrated);
      setStatusMessage(`Opened "${opened.filename}".`);
    } catch {
      setStatusMessage(t("errors.invalidDocument"));
    }
  }, [ipc, openDocumentInNewTab]);

  // M9: Handle .essaymap files double-clicked in Windows Explorer when installed as an Edge PWA.
  useEffect(() => {
    if (!ipc.openPackageBytes) {
      return;
    }
    registerLaunchQueueHandler((opened) => {
      void ipc.openPackageBytes?.(opened.filename, opened.bytes).then((loaded) => {
        const parsed = JSON.parse(loaded.documentJson) as MapDocumentModel;
        openDocumentInNewTab(parsed);
        setStatusMessage(`Opened "${loaded.filename}".`);
      });
    });
  }, [ipc, openDocumentInNewTab]);

  const replaceActiveTabDocument = useCallback(
    (loadedDoc: MapDocumentModel, markClean: boolean) => {
      updateActiveTab((tab) => ({
        ...tab,
        history: markClean
          ? { past: [], present: loadedDoc, future: [] }
          : { past: [...tab.history.past, tab.history.present], present: loadedDoc, future: [] },
        savedDoc: markClean ? loadedDoc : tab.savedDoc,
        selectedNodeId: loadedDoc.rootNodeId,
        selectedNodeIds: new Set([loadedDoc.rootNodeId]),
        editingNodeId: null,
      }));
    },
    [updateActiveTab],
  );

  // M6: Conflict & Crash Recovery handlers.
  const handleConflictOverwrite = async () => {
    if (!externalConflict) {
      return;
    }
    const res = await ipc.autosaveMap?.({
      docId: activeTab.id,
      title: getTabTitle(activeTab),
      documentJson: JSON.stringify(sanitiseDocumentForSerialization(doc)),
      forceOverwrite: true,
    });
    setExternalConflict(null);
    if (res?.status === "saved") {
      lastFailedSaveDocRef.current = null;
      updateActiveTab((tab) => ({ ...tab, savedDoc: tab.history.present }));
      setStatusMessage(t("statusBar.saved"));
    }
    restoreWorkspaceFocus();
  };

  const handleConflictSaveCopy = async () => {
    if (!externalConflict) {
      return;
    }
    await ipc.autosaveMap?.({
      docId: activeTab.id,
      title: getTabTitle(activeTab),
      documentJson: JSON.stringify(sanitiseDocumentForSerialization(doc)),
      saveAsCopy: true,
    });
    setExternalConflict(null);
    setStatusMessage(t("statusBar.saved"));
    restoreWorkspaceFocus();
  };

  const handleConflictReload = () => {
    if (externalConflict?.externalDocumentJson) {
      const parsed = parseDocumentJson(externalConflict.externalDocumentJson);
      if (parsed) {
        lastFailedSaveDocRef.current = null;
        replaceActiveTabDocument(parsed, true);
        setStatusMessage(t("statusBar.saved"));
      }
    }
    setExternalConflict(null);
    restoreWorkspaceFocus();
  };

  const handleResolveRecovery = async (item: RecoveryItem, action: "accept" | "discard") => {
    await ipc.resolveRecovery?.(item.docId, action);
    if (action === "accept") {
      const parsed = parseDocumentJson(item.documentJson);
      if (parsed) {
        replaceActiveTabDocument(parsed, false);
      }
    }
    setPendingRecoveries((prev) => prev.filter((entry) => entry.docId !== item.docId));
    restoreWorkspaceFocus();
  };

  // M6: Version History handlers.
  const handleOpenVersionHistory = async () => {
    const listed = (await ipc.listVersions?.(activeTab.id)) ?? [];
    setVersionsList(listed);
    setVersionHistoryOpen(true);
  };

  const handleSaveManualVersion = async (label: string) => {
    const created = await ipc.createVersion?.(
      activeTab.id,
      JSON.stringify(sanitiseDocumentForSerialization(doc)),
      "manual",
      label || undefined,
    );
    if (created) {
      setVersionsList((prev) => [created, ...prev]);
    }
  };

  const handleRestoreVersion = async (version: VersionSummary) => {
    const restored = await ipc.restoreVersion?.(activeTab.id, version.versionId);
    const json = restored?.documentJson ?? version.documentJson;
    if (json) {
      const parsed = parseDocumentJson(json);
      if (parsed) {
        replaceActiveTabDocument(parsed, false);
      }
    }
    setVersionHistoryOpen(false);
    restoreWorkspaceFocus();
  };

  const handleOpenVersionAsNewMap = async (version: VersionSummary) => {
    let json = version.documentJson;
    if (!json) {
      const restored = await ipc.restoreVersion?.(activeTab.id, version.versionId);
      json = restored?.documentJson;
    }
    if (json) {
      const parsed = parseDocumentJson(json);
      if (parsed) {
        openDocumentInNewTab(parsed);
      }
    }
    setVersionHistoryOpen(false);
    restoreWorkspaceFocus();
  };

  // M6: Map Library & Offline Search handlers.
  const handleOpenLibrary = async () => {
    const listed = await ipc.listLibrary?.();
    if (listed) {
      setLibraryListing(listed);
    }
    setLibrarySearchResults([]);
    setLibraryOpen(true);
  };

  const handleAddLibraryFolder = async (folderPath: string) => {
    const updated = await ipc.addLibraryFolder?.(folderPath);
    if (updated) {
      setLibraryListing(updated);
    }
  };

  const handleSearchLibrary = async (query: string) => {
    const results = (await ipc.searchLibrary?.(query)) ?? [];
    setLibrarySearchResults(results);
  };

  const handleOpenLibraryEntry = (entry: LibraryEntry) => {
    const parsed = entry.documentJson
      ? parseDocumentJson(entry.documentJson)
      : createInitialEssayMap(entry.title);
    if (parsed) {
      openDocumentInNewTab(parsed);
    }
    setLibraryOpen(false);
    restoreWorkspaceFocus();
  };

  const handleOpenLibrarySearchResult = (result: LibrarySearchResult) => {
    const parsed = result.documentJson
      ? parseDocumentJson(result.documentJson)
      : createInitialEssayMap(result.title);
    if (parsed) {
      openDocumentInNewTab(parsed);
    }
    setLibraryOpen(false);
    restoreWorkspaceFocus();
  };

  // M6: In-map Find & Replace helpers.
  const searchMatches = findOpen ? findInDocument(doc, findQuery, false) : [];
  const safeMatchIdx =
    searchMatches.length > 0 ? ((activeMatchIdx % searchMatches.length) + searchMatches.length) % searchMatches.length : 0;

  const handleFindQueryChange = (value: string) => {
    setFindQuery(value);
    setActiveMatchIdx(0);
    const nextMatches = findInDocument(doc, value, false);
    if (nextMatches.length > 0) {
      selectSingle(nextMatches[0].nodeId);
    }
  };

  const handleStepMatch = (delta: 1 | -1) => {
    if (searchMatches.length === 0) {
      return;
    }
    const nextIdx = (safeMatchIdx + delta + searchMatches.length) % searchMatches.length;
    setActiveMatchIdx(nextIdx);
    selectSingle(searchMatches[nextIdx].nodeId);
  };

  const handleReplaceCurrentMatch = () => {
    const target = searchMatches[safeMatchIdx];
    if (!target) {
      return;
    }
    commitDoc((current) => {
      const res = replaceInDocument(current, findQuery, replaceDraft, false, target.nodeId);
      return res.replacedCount > 0 ? res.doc : null;
    });
  };

  const handleReplaceAllMatches = () => {
    if (searchMatches.length === 0) {
      return;
    }
    commitDoc((current) => {
      const res = replaceInDocument(current, findQuery, replaceDraft, false);
      return res.replacedCount > 0 ? res.doc : null;
    });
  };

  const handleCloseFind = () => {
    setFindOpen(false);
    restoreWorkspaceFocus();
  };

  const renderRichNoteSpan = (span: RichTextSpanModel, index: number): ReactNode => {
    let content: ReactNode = span.text;
    if (span.underline) {
      content = <u>{content}</u>;
    }
    if (span.italic) {
      content = <em>{content}</em>;
    }
    if (span.bold) {
      content = <strong>{content}</strong>;
    }
    if (span.href) {
      const url = span.href;
      content = (
        <a
          href={url}
          onClick={(e) => {
            e.preventDefault();
            void ipc.openExternalUrl?.(url);
          }}
        >
          {content}
        </a>
      );
    }
    return <span key={index}>{content}</span>;
  };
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
      data-text-scale={String(textScalePercent)}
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
          {activeRibbonTab === "file" && (
            <>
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
                data-ribbon-group="file"
                title={t("ribbon.openPackage")}
                onClick={() => void handleOpenPackage()}
              >
                {t("ribbon.openPackage")}
              </button>
              <button
                type="button"
                data-ribbon-group="file"
                title={t("ribbon.savePackage")}
                onClick={() => void handleSavePackage()}
              >
                {t("ribbon.savePackage")}
              </button>
              <button
                type="button"
                data-ribbon-group="file"
                title={t("ribbon.importMap")}
                onClick={() => setImportModalOpen(true)}
              >
                {t("ribbon.importMap")}
              </button>
              <button
                type="button"
                data-ribbon-group="file"
                title={t("ribbon.versionHistory")}
                onClick={() => void handleOpenVersionHistory()}
              >
                {t("ribbon.versionHistory")}
              </button>
              <button
                type="button"
                data-ribbon-group="file"
                title={t("ribbon.aboutLicences")}
                onClick={() => setAboutModalOpen(true)}
              >
                {t("ribbon.aboutLicences")}
              </button>
              <button
                type="button"
                data-ribbon-group="file"
                title={t("ribbon.options")}
                onClick={handleOpenOptions}
              >
                {t("ribbon.options")}
              </button>
            </>
          )}

          {activeRibbonTab === "home" && (
            <>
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
                data-ribbon-group="home"
                title={isSelectedCollapsed ? t("ribbon.expandBranch") : t("ribbon.collapseBranch")}
                onClick={handleToggleCollapseSelected}
                disabled={!selectedHasChildren && !isSelectedCollapsed}
              >
                {isSelectedCollapsed ? t("ribbon.expandBranch") : t("ribbon.collapseBranch")}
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
            </>
          )}

          {activeRibbonTab === "insert" && (
            <>
              <button
                type="button"
                data-ribbon-group="insert"
                title={`${t("ribbon.addChild")} (Tab)`}
                onClick={() => handleAddChild(selectedNodeId)}
              >
                {t("ribbon.addChild")}
              </button>
              <button
                type="button"
                data-ribbon-group="insert"
                title={`${t("ribbon.addSibling")} (Enter)`}
                onClick={() => handleAddSibling(selectedNodeId)}
              >
                {t("ribbon.addSibling")}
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
            </>
          )}

          {activeRibbonTab === "view" && (
            <>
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
                data-ribbon-group="view"
                aria-expanded={inspectorOpen}
                title={t("ribbon.toggleInspector")}
                onClick={() => setInspectorOpen((open) => !open)}
              >
                {t("ribbon.toggleInspector")}
              </button>
            </>
          )}

          {activeRibbonTab === "export" && (
            <>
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
                data-ribbon-group="export"
                title={t("ribbon.exportOptions")}
                onClick={() => setExportModalOpen(true)}
              >
                {t("ribbon.exportOptions")}
              </button>
            </>
          )}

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
          <button
            type="button"
            className="map-library-button"
            onClick={() => void handleOpenLibrary()}
          >
            {t("tabs.mapLibrary")}
          </button>
        </nav>

        <main aria-label={t("a11y.workspaceLabel")} className="essaymap-workspace">
          {findOpen && (
            <FindReplaceBar
              query={findQuery}
              replacement={replaceDraft}
              matchCount={searchMatches.length}
              activeMatchIndex={safeMatchIdx}
              onQueryChange={handleFindQueryChange}
              onReplacementChange={setReplaceDraft}
              onPreviousMatch={() => handleStepMatch(-1)}
              onNextMatch={() => handleStepMatch(1)}
              onReplaceCurrent={handleReplaceCurrentMatch}
              onReplaceAll={handleReplaceAllMatches}
              onClose={handleCloseFind}
            />
          )}
          {viewMode === "map" ? (
            <MapView
              doc={doc}
              zoom={zoom}
              viewport={viewport}
              textScale={textScalePercent / 100}
              selectedNodeId={selectedNodeId}
              selectedNodeIds={selectedNodeIds}
              editingNodeId={editingNodeId}
              editDraft={editDraft}
              focusRestoreTick={focusRestoreTick}
              suppressAutoFocus={findOpen}
              onSelectNode={handleSelectNode}
              onStartEdit={handleStartEdit}
              onStartEditWithChar={handleStartEditWithChar}
              onEditDraftChange={handleEditDraftChange}
              onCommitEdit={handleCommitEdit}
              onCancelEdit={handleCancelEdit}
              onAddChild={handleAddChild}
              onAddSibling={handleAddSibling}
              onReorderSibling={handleReorderSibling}
              onRequestDeleteSubtree={handleRequestDeleteSubtree}
              onDeleteNodeOnly={handleDeleteNodeOnly}
              onMoveNodeSubtree={handleMoveNodeSubtree}
              onPanViewport={handlePanViewport}
            />
          ) : (
            <OutlineView
              doc={doc}
              selectedNodeId={selectedNodeId}
              editingNodeId={editingNodeId}
              editDraft={editDraft}
              focusRestoreTick={focusRestoreTick}
              suppressAutoFocus={findOpen}
              onSelectNode={handleSelectNode}
              onStartEdit={handleStartEdit}
              onStartEditWithChar={handleStartEditWithChar}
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
              onToggleCollapse={handleSetNodeCollapsed}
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
            {inspectorAlert && (
              <div role="alert" className="inspector-alert">
                {inspectorAlert}
              </div>
            )}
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

                <div className="inspector-section">
                  <div className="note-format-toolbar">
                    <button
                      type="button"
                      aria-pressed={noteFormatDraft.bold}
                      onClick={() => handleToggleNoteFormat("bold")}
                    >
                      {t("inspector.noteBold")}
                    </button>
                    <button
                      type="button"
                      aria-pressed={noteFormatDraft.italic}
                      onClick={() => handleToggleNoteFormat("italic")}
                    >
                      {t("inspector.noteItalic")}
                    </button>
                    <button
                      type="button"
                      aria-pressed={noteFormatDraft.underline}
                      onClick={() => handleToggleNoteFormat("underline")}
                    >
                      {t("inspector.noteUnderline")}
                    </button>
                  </div>

                  <label className="inspector-field">
                    <span>{t("inspector.notes")}</span>
                    <textarea
                      rows={4}
                      value={selectedNode.note ?? ""}
                      onChange={(e) => handleNoteChange(e.target.value)}
                    />
                  </label>

                  {selectedNode.noteRichText && selectedNode.noteRichText.length > 0 && (
                    <div data-testid="note-rich-preview" className="note-rich-preview">
                      {selectedNode.noteRichText.map(renderRichNoteSpan)}
                    </div>
                  )}
                </div>

                <div className="inspector-section">
                  <h3>{t("inspector.links")}</h3>
                  <label className="inspector-field">
                    <span>{t("inspector.hyperlinkUrl")}</span>
                    <input
                      type="text"
                      value={linkUrlDraft}
                      onChange={(e) => setLinkUrlDraft(e.target.value)}
                    />
                  </label>
                  <label className="inspector-field">
                    <span>{t("inspector.hyperlinkLabel")}</span>
                    <input
                      type="text"
                      value={linkLabelDraft}
                      onChange={(e) => setLinkLabelDraft(e.target.value)}
                    />
                  </label>
                  <button type="button" onClick={handleAddHyperlink}>
                    {t("inspector.addHyperlink")}
                  </button>
                  {(selectedNode.links?.length ?? 0) > 0 && (
                    <ul className="link-list">
                      {selectedNode.links!.map((link, idx) => (
                        <li key={`${link.url}-${idx}`} className="link-item">
                          <a
                            href={link.url}
                            onClick={(e) => {
                              e.preventDefault();
                              void ipc.openExternalUrl?.(link.url);
                            }}
                          >
                            {link.label || link.url}
                          </a>
                          <button
                            type="button"
                            aria-label={t("inspector.removeHyperlink")}
                            onClick={() =>
                              commitDoc((current) =>
                                removeNodeLink(current, selectedNode.id, idx),
                              )
                            }
                          >
                            ×
                          </button>
                        </li>
                      ))}
                    </ul>
                  )}
                </div>

                <div className="inspector-section">
                  <h3>{t("inspector.style")}</h3>
                  <label className="inspector-field">
                    <span>{t("inspector.nodeShape")}</span>
                    <select
                      value={selectedNode.style?.shape ?? "rounded"}
                      onChange={(e) =>
                        commitDoc((current) =>
                          updateNodeStyle(current, selectedNode.id, {
                            shape: e.target.value as NodeShapeModel,
                          }),
                        )
                      }
                    >
                      <option value="rounded">{t("inspector.shapeRounded")}</option>
                      <option value="rectangle">{t("inspector.shapeRectangle")}</option>
                      <option value="pill">{t("inspector.shapePill")}</option>
                      <option value="stadium">{t("inspector.shapeStadium")}</option>
                      <option value="underline">{t("inspector.shapeUnderline")}</option>
                    </select>
                  </label>

                  <label className="inspector-field">
                    <span>{t("inspector.textAlignment")}</span>
                    <select
                      value={selectedNode.style?.alignment ?? "left"}
                      onChange={(e) =>
                        commitDoc((current) =>
                          updateNodeStyle(current, selectedNode.id, {
                            alignment: e.target.value as TextAlignmentModel,
                          }),
                        )
                      }
                    >
                      <option value="left">{t("inspector.alignLeft")}</option>
                      <option value="centre">{t("inspector.alignCentre")}</option>
                      <option value="right">{t("inspector.alignRight")}</option>
                    </select>
                  </label>

                  <label className="inspector-field">
                    <span>{t("inspector.nodeFontSize")}</span>
                    <input
                      type="number"
                      min={MIN_NODE_FONT_SIZE}
                      max={MAX_NODE_FONT_SIZE}
                      value={fontSizeDraft}
                      onChange={(e) => handleFontSizeDraftChange(e.target.value)}
                    />
                  </label>

                  <label className="inspector-field">
                    <span>{t("inspector.fillColour")}</span>
                    <input
                      type="color"
                      value={selectedNode.style?.fillColour ?? "#ffffff"}
                      onChange={(e) =>
                        commitDoc((current) =>
                          updateNodeStyle(current, selectedNode.id, {
                            fillColour: e.target.value,
                          }),
                        )
                      }
                    />
                  </label>

                  <label className="inspector-field">
                    <span>{t("inspector.borderColour")}</span>
                    <input
                      type="color"
                      value={selectedNode.style?.borderColour ?? "#cbd2d9"}
                      onChange={(e) =>
                        commitDoc((current) =>
                          updateNodeStyle(current, selectedNode.id, {
                            borderColour: e.target.value,
                          }),
                        )
                      }
                    />
                  </label>

                  <label className="inspector-field">
                    <span>{t("inspector.nodeIcon")}</span>
                    <select
                      value={selectedNode.icon ?? ""}
                      onChange={(e) =>
                        commitDoc((current) =>
                          setNodeIcon(current, selectedNode.id, e.target.value || null),
                        )
                      }
                    >
                      <option value="">{t("inspector.iconNone")}</option>
                      {CURATED_ICONS.map((icon) => (
                        <option key={icon.id} value={icon.id}>
                          {icon.label}
                        </option>
                      ))}
                    </select>
                  </label>
                </div>

                <div className="inspector-section">
                  <h3>{t("inspector.tags")}</h3>
                  <label className="inspector-field">
                    <span>{t("inspector.addTag")}</span>
                    <input
                      type="text"
                      value={tagDraft}
                      onChange={(e) => setTagDraft(e.target.value)}
                    />
                  </label>
                  <button type="button" onClick={handleAddTag}>
                    {t("inspector.addTag")}
                  </button>
                  <ul aria-label={t("inspector.nodeTags")} className="tag-list">
                    {(selectedNode.metadata?.tags ?? []).map((tag) => (
                      <li key={tag} className="tag-chip">
                        <span>{tag}</span>
                        <button
                          type="button"
                          aria-label={t("inspector.removeTag", { tag })}
                          onClick={() =>
                            commitDoc((current) =>
                              removeNodeTag(current, selectedNode.id, tag),
                            )
                          }
                        >
                          ×
                        </button>
                      </li>
                    ))}
                  </ul>
                </div>

                <div className="inspector-section">
                  <h3>{t("inspector.attachments")}</h3>
                  <label className="inspector-field">
                    <span>{t("inspector.imageAltText")}</span>
                    <input
                      type="text"
                      value={imageAltDraft}
                      onChange={(e) => setImageAltDraft(e.target.value)}
                    />
                  </label>
                  <label className="inspector-field">
                    <span>{t("inspector.attachFile")}</span>
                    <input type="file" onChange={handleAttachFile} />
                  </label>
                  {(selectedNode.attachments?.length ?? 0) > 0 && (
                    <ul className="attachment-list">
                      {selectedNode.attachments!.map((att) => (
                        <li key={att.id} className="attachment-item">
                          {att.kind === "image" ? (
                            <button
                              type="button"
                              aria-label={t("inspector.openImageNamed", {
                                filename: att.filename,
                              })}
                              className="attachment-image-button"
                              onClick={(e) => handleOpenLightbox(att, e.currentTarget)}
                            >
                              <svg
                                aria-hidden="true"
                                viewBox="0 0 24 24"
                                width="16"
                                height="16"
                                fill="none"
                                stroke="currentColor"
                                strokeWidth="2"
                              >
                                <rect x="3" y="3" width="18" height="18" rx="2" />
                                <circle cx="8.5" cy="8.5" r="1.5" />
                                <path d="M21 15l-5-5L5 21" />
                              </svg>
                              <span>{att.filename}</span>
                            </button>
                          ) : (
                            <span>{att.filename}</span>
                          )}
                          <button
                            type="button"
                            aria-label={t("inspector.removeAttachment", {
                              filename: att.filename,
                            })}
                            onClick={() =>
                              commitDoc((current) =>
                                removeNodeAttachment(current, selectedNode.id, att.id),
                              )
                            }
                          >
                            ×
                          </button>
                        </li>
                      ))}
                    </ul>
                  )}
                </div>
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

      {lightboxAttachment && (
        <ImageLightboxModal attachment={lightboxAttachment} onClose={handleCloseLightbox} />
      )}

      {externalConflict && (
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="external-conflict-title"
          className="modal-backdrop"
        >
          <div className="modal-card">
            <h2 id="external-conflict-title">{t("dialogs.externalModTitle")}</h2>
            <p>{t("dialogs.externalModDescription")}</p>
            <div className="modal-actions">
              <button type="button" onClick={() => void handleConflictOverwrite()}>
                {t("dialogs.overwrite")}
              </button>
              <button type="button" onClick={() => void handleConflictSaveCopy()}>
                {t("dialogs.saveAsCopy")}
              </button>
              <button type="button" onClick={handleConflictReload}>
                {t("dialogs.reloadExternal")}
              </button>
            </div>
          </div>
        </div>
      )}

      {pendingRecoveries.length > 0 && (
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="crash-recovery-title"
          className="modal-backdrop"
        >
          <div className="modal-card">
            <h2 id="crash-recovery-title">{t("dialogs.crashRecoveryTitle")}</h2>
            <p>{t("dialogs.crashRecoveryDescription")}</p>
            <p>
              <strong>{pendingRecoveries[0].title}</strong> ({pendingRecoveries[0].savedAt})
            </p>
            <div className="modal-actions">
              <button
                type="button"
                onClick={() => void handleResolveRecovery(pendingRecoveries[0], "discard")}
              >
                {t("dialogs.discard")}
              </button>
              <button
                type="button"
                onClick={() => void handleResolveRecovery(pendingRecoveries[0], "accept")}
              >
                {t("dialogs.recover")}
              </button>
            </div>
          </div>
        </div>
      )}

      {versionHistoryOpen && (
        <VersionHistoryModal
          versions={versionsList}
          onSaveVersion={(label) => void handleSaveManualVersion(label)}
          onRestoreVersion={(ver) => void handleRestoreVersion(ver)}
          onOpenVersionAsNewMap={(ver) => void handleOpenVersionAsNewMap(ver)}
          onClose={() => {
            setVersionHistoryOpen(false);
            restoreWorkspaceFocus();
          }}
        />
      )}

      {libraryOpen && (
        <MapLibraryModal
          listing={libraryListing}
          searchResults={librarySearchResults}
          onAddFolder={(folder) => void handleAddLibraryFolder(folder)}
          onSearchLibrary={(query) => void handleSearchLibrary(query)}
          onOpenMapEntry={handleOpenLibraryEntry}
          onOpenSearchResult={handleOpenLibrarySearchResult}
          onClose={() => {
            setLibraryOpen(false);
            restoreWorkspaceFocus();
          }}
        />
      )}

      {exportModalOpen && (
        <ExportModal
          title={getTabTitle(activeTab)}
          selectedNodeId={selectedNodeId}
          onExportDocx={handleExportDocxWithOptions}
          onExportStructured={handleExportStructured}
          onExportPng={handleExportPng}
          onClose={() => {
            setExportModalOpen(false);
            restoreWorkspaceFocus();
          }}
        />
      )}

      {importModalOpen && (
        <ImportModal
          onImportDocument={(importedDoc) => {
            openDocumentInNewTab(importedDoc);
            setImportModalOpen(false);
            restoreWorkspaceFocus();
          }}
          onClose={() => {
            setImportModalOpen(false);
            restoreWorkspaceFocus();
          }}
        />
      )}

      {aboutModalOpen && (
        <AboutLicencesModal
          onClose={() => {
            setAboutModalOpen(false);
            restoreWorkspaceFocus();
          }}
        />
      )}
    </div>
  );
}

export default App;
