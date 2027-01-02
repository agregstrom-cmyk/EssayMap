import { invoke } from "@tauri-apps/api/core";
import { createWasmIpc } from "../pwa/wasmIpc";

export interface SavePackagePayload {
  docId: string;
  title: string;
  documentJson: string;
  assetsBase64?: Record<string, string>;
  saveAs?: boolean;
}

export interface SavePackageResult {
  success: boolean;
  filename?: string;
  message: string;
}

export interface OpenedPackageResult {
  filename: string;
  documentJson: string;
  metadataJson?: string;
  assetsBase64?: Record<string, string>;
}

export interface ExportDocxPayload {
  title: string;
  documentJson: string;
  applyMapFont: boolean;
  level4Mode: "multilevelList" | "headings";
  preset?: "essayOutline" | "bulletPlan" | "selectedBranch";
  selectedBranchNodeId?: string;
  includeNotes?: boolean;
  includeImages?: boolean;
  includeCrossLinks?: boolean;
  includeDetached?: boolean;
  includeTagsAndIcons?: boolean;
  assetsBase64?: Record<string, string>;
}

export interface ExportDocxResult {
  success: boolean;
  outputPath?: string;
  message: string;
  warnings?: string[];
}

export interface ExportStructuredPayload {
  format: "markdown" | "opml";
  title: string;
  documentJson: string;
  includeNotes: boolean;
  includeDetached: boolean;
  includeCrossLinks?: boolean;
  includeTagsAndIcons?: boolean;
}

export interface ExportPngPayload {
  title: string;
  documentJson: string;
  scale: 1 | 2 | 3;
  transparentBackground: boolean;
}

export interface AutosavePayload {
  docId: string;
  title: string;
  documentJson: string;
  forceOverwrite?: boolean;
  saveAsCopy?: boolean;
}

export interface AutosaveResult {
  status: "saved" | "failed" | "external-modification";
  savedAt?: string;
  message?: string;
  externalDocumentJson?: string;
}

export interface RecoveryItem {
  docId: string;
  title: string;
  savedAt: string;
  documentJson: string;
}

export interface VersionSummary {
  versionId: string;
  timestamp: string;
  trigger: "close" | "manual" | "preRestore";
  label?: string;
  nodeCount: number;
  documentJson?: string;
}

export interface LibraryEntry {
  docId: string;
  title: string;
  path: string;
  nodeCount: number;
  savedAt: string;
  documentJson?: string;
}

export interface LibrarySearchResult {
  docId: string;
  title: string;
  path: string;
  nodeId: string;
  snippet: string;
  documentJson?: string;
}

export interface LibraryListing {
  defaultFolder: string;
  customFolders: string[];
  maps: LibraryEntry[];
  recents: LibraryEntry[];
}

export interface EssayMapIpc {
  exportDocx: (payload: ExportDocxPayload) => Promise<ExportDocxResult>;
  exportStructured?: (payload: ExportStructuredPayload) => Promise<ExportDocxResult>;
  exportPng?: (payload: ExportPngPayload) => Promise<ExportDocxResult>;
  savePackage?: (payload: SavePackagePayload) => Promise<SavePackageResult>;
  openPackage?: () => Promise<OpenedPackageResult | null>;
  openPackageBytes?: (filename: string, bytes: Uint8Array) => Promise<OpenedPackageResult>;
  openExternalUrl?: (url: string) => Promise<void>;
  autosaveMap?: (payload: AutosavePayload) => Promise<AutosaveResult>;
  listRecoveries?: () => Promise<RecoveryItem[]>;
  resolveRecovery?: (docId: string, action: "accept" | "discard") => Promise<void>;
  listVersions?: (docId: string) => Promise<VersionSummary[]>;
  createVersion?: (
    docId: string,
    documentJson: string,
    trigger: "close" | "manual",
    label?: string,
  ) => Promise<VersionSummary>;
  restoreVersion?: (docId: string, versionId: string) => Promise<{ documentJson: string }>;
  listLibrary?: () => Promise<LibraryListing>;
  addLibraryFolder?: (folderPath: string) => Promise<LibraryListing>;
  searchLibrary?: (query: string) => Promise<LibrarySearchResult[]>;
}

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function isVitestRuntime(): boolean {
  return (
    typeof import.meta !== "undefined" &&
    typeof (import.meta as { env?: { MODE?: string } }).env !== "undefined" &&
    (import.meta as { env?: { MODE?: string } }).env?.MODE === "test"
  );
}

const previewTestIpc: EssayMapIpc = {
  async exportDocx(payload: ExportDocxPayload): Promise<ExportDocxResult> {
    if (isTauriRuntime()) {
      return invoke<ExportDocxResult>("export_docx_default", {
        title: payload.title,
        documentJson: payload.documentJson,
        applyMapFont: payload.applyMapFont,
        level4Mode: payload.level4Mode,
      });
    }

    return {
      success: true,
      message: `Prepared Word export for "${payload.title}" (browser preview mode).`,
    };
  },
  async exportStructured(payload: ExportStructuredPayload): Promise<ExportDocxResult> {
    const ext = payload.format === "markdown" ? "md" : "opml";
    return {
      success: true,
      message: `Exported "${payload.title}.${ext}" successfully.`,
      warnings: [],
    };
  },
  async exportPng(payload: ExportPngPayload): Promise<ExportDocxResult> {
    return {
      success: true,
      message: `Exported "${payload.title}.png" at ${payload.scale}x scale successfully.`,
      warnings: [],
    };
  },
  async openExternalUrl(url: string): Promise<void> {
    if (typeof window !== "undefined" && !isTauriRuntime()) {
      window.open(url, "_blank", "noopener,noreferrer");
    }
  },
  async autosaveMap(): Promise<AutosaveResult> {
    return { status: "saved", savedAt: new Date().toISOString() };
  },
  async listRecoveries(): Promise<RecoveryItem[]> {
    return [];
  },
  async resolveRecovery(): Promise<void> {},
  async listVersions(): Promise<VersionSummary[]> {
    return [];
  },
  async createVersion(_docId, documentJson, trigger, label): Promise<VersionSummary> {
    let nodeCount = 1;
    try {
      const parsed = JSON.parse(documentJson) as { nodes?: unknown[] };
      if (Array.isArray(parsed.nodes)) {
        nodeCount = parsed.nodes.length;
      }
    } catch {
      // ignore
    }
    return {
      versionId: `ver_${Date.now()}`,
      timestamp: new Date().toISOString(),
      trigger,
      label,
      nodeCount,
      documentJson,
    };
  },
  async listLibrary(): Promise<LibraryListing> {
    return {
      defaultFolder: "Documents\\EssayMap",
      customFolders: [],
      maps: [],
      recents: [],
    };
  },
  async addLibraryFolder(folderPath: string): Promise<LibraryListing> {
    return {
      defaultFolder: "Documents\\EssayMap",
      customFolders: [folderPath],
      maps: [],
      recents: [],
    };
  },
  async searchLibrary(): Promise<LibrarySearchResult[]> {
    return [];
  },
};

export const defaultIpc: EssayMapIpc =
  !isTauriRuntime() && !isVitestRuntime() ? createWasmIpc() : previewTestIpc;
