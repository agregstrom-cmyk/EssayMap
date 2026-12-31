import { invoke } from "@tauri-apps/api/core";

export interface ExportDocxPayload {
  title: string;
  documentJson: string;
  applyMapFont: boolean;
  level4Mode: "multilevelList" | "headings";
}

export interface ExportDocxResult {
  success: boolean;
  outputPath?: string;
  message: string;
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

export const defaultIpc: EssayMapIpc = {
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
