import type {
  EssayMapIpc,
  ExportDocxPayload,
  ExportDocxResult,
  ExportPngPayload,
  ExportStructuredPayload,
  OpenedPackageResult,
  SavePackagePayload,
  SavePackageResult,
} from "../ipc/client";
import {
  openBinaryFile,
  sanitiseFilenameStem,
  saveBinaryFile,
  type FileSystemFileHandleLike,
  type OpenBinaryFileOptions,
  type OpenedBinaryFile,
  type SaveBinaryFileOptions,
  type SaveBinaryFileResult,
} from "./fileIO";
import { createPwaStorage, type PwaStorage } from "./pwaStorage";
import { loadWasmEngine, type WasmEngineBridge } from "./wasmBridge";

export interface WasmIpcDeps {
  loadEngine?: () => Promise<WasmEngineBridge>;
  storage?: PwaStorage;
  saveFile?: (options: SaveBinaryFileOptions) => Promise<SaveBinaryFileResult>;
  openFile?: (options: OpenBinaryFileOptions) => Promise<OpenedBinaryFile | null>;
}

function buildDocxOptionsJson(payload: ExportDocxPayload): string {
  const preset =
    payload.preset === "bulletPlan"
      ? "bulletPlan"
      : payload.preset === "selectedBranch" && payload.selectedBranchNodeId
        ? { selectedBranch: { rootNodeId: payload.selectedBranchNodeId } }
        : "essayOutline";

  return JSON.stringify({
    preset,
    level4Mode: payload.level4Mode,
    applyMapFont: payload.applyMapFont,
    includeNotes: payload.includeNotes ?? true,
    includeImages: payload.includeImages ?? true,
    includeCrossLinks: payload.includeCrossLinks ?? false,
    includeDetached: payload.includeDetached ?? false,
    includeTagsAndIcons: payload.includeTagsAndIcons ?? false,
  });
}

export function createWasmIpc(deps: WasmIpcDeps = {}): EssayMapIpc {
  const getEngine = deps.loadEngine ?? loadWasmEngine;
  const storage = deps.storage ?? createPwaStorage();
  const saveFile = deps.saveFile ?? saveBinaryFile;
  const openFile = deps.openFile ?? openBinaryFile;
  const fileHandles = new Map<string, FileSystemFileHandleLike>();

  return {
    async exportDocx(payload: ExportDocxPayload): Promise<ExportDocxResult> {
      try {
        const engine = await getEngine();
        const result = await engine.exportDocxBytes(
          payload.documentJson,
          buildDocxOptionsJson(payload),
          payload.assetsBase64,
        );
        const filename = `${sanitiseFilenameStem(payload.title)}.docx`;
        const saved = await saveFile({
          suggestedName: filename,
          mimeType:
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
          extension: ".docx",
          description: "Microsoft Word Document",
          bytes: result.bytes,
        });
        return {
          success: true,
          outputPath: saved.filename,
          message: result.summary,
          warnings: result.warnings,
        };
      } catch (err) {
        return {
          success: false,
          message: err instanceof Error ? err.message : String(err),
        };
      }
    },

    async exportStructured(payload: ExportStructuredPayload): Promise<ExportDocxResult> {
      try {
        const engine = await getEngine();
        const optionsJson =
          payload.format === "markdown"
            ? JSON.stringify({
                includeNotes: payload.includeNotes,
                includeDetached: payload.includeDetached,
                includeCrossLinks: payload.includeCrossLinks ?? false,
                includeTagsAndIcons: payload.includeTagsAndIcons ?? false,
              })
            : JSON.stringify({
                includeNotes: payload.includeNotes,
                includeDetached: payload.includeDetached,
              });
        const result = await engine.exportStructuredText(
          payload.format,
          payload.documentJson,
          optionsJson,
        );
        const ext = payload.format === "markdown" ? ".md" : ".opml";
        const mime = payload.format === "markdown" ? "text/markdown" : "text/x-opml";
        const saved = await saveFile({
          suggestedName: `${sanitiseFilenameStem(payload.title)}${ext}`,
          mimeType: mime,
          extension: ext,
          description: payload.format === "markdown" ? "Markdown Outline" : "OPML 2.0 Outline",
          bytes: new TextEncoder().encode(result.content),
        });
        return {
          success: true,
          outputPath: saved.filename,
          message: result.summary,
          warnings: result.warnings,
        };
      } catch (err) {
        return {
          success: false,
          message: err instanceof Error ? err.message : String(err),
        };
      }
    },

    async exportPng(payload: ExportPngPayload): Promise<ExportDocxResult> {
      try {
        const engine = await getEngine();
        const result = await engine.exportPngBytes(
          payload.documentJson,
          JSON.stringify({
            scale: payload.scale,
            transparentBackground: payload.transparentBackground,
          }),
        );
        const saved = await saveFile({
          suggestedName: `${sanitiseFilenameStem(payload.title)}.png`,
          mimeType: "image/png",
          extension: ".png",
          description: "PNG Image",
          bytes: result.bytes,
        });
        return {
          success: true,
          outputPath: saved.filename,
          message: result.summary,
          warnings: result.warnings,
        };
      } catch (err) {
        return {
          success: false,
          message: err instanceof Error ? err.message : String(err),
        };
      }
    },

    async savePackage(payload: SavePackagePayload): Promise<SavePackageResult> {
      try {
        const engine = await getEngine();
        const zipBytes = await engine.packageToEssaymapBytes(
          payload.documentJson,
          payload.assetsBase64,
        );
        const existingHandle = payload.saveAs ? undefined : fileHandles.get(payload.docId);
        const saved = await saveFile({
          suggestedName: `${sanitiseFilenameStem(payload.title)}.essaymap`,
          mimeType: "application/vnd.essaymap+zip",
          extension: ".essaymap",
          description: "EssayMap Document",
          bytes: zipBytes,
          existingHandle,
        });
        if (saved.handle) {
          fileHandles.set(payload.docId, saved.handle);
        }
        await storage.autosaveMap({
          docId: payload.docId,
          title: payload.title,
          documentJson: payload.documentJson,
        });
        return {
          success: true,
          filename: saved.filename,
          message: `Saved "${saved.filename}" locally.`,
        };
      } catch (err) {
        return {
          success: false,
          message: err instanceof Error ? err.message : String(err),
        };
      }
    },

    async openPackage(): Promise<OpenedPackageResult | null> {
      const opened = await openFile({
        extension: ".essaymap",
        mimeType: "application/vnd.essaymap+zip",
        description: "EssayMap Document",
      });
      if (!opened) {
        return null;
      }
      const engine = await getEngine();
      const loaded = await engine.loadEssaymapBytes(opened.bytes);
      if (opened.handle) {
        try {
          const parsed = JSON.parse(loaded.metadataJson) as { docId?: string };
          if (parsed.docId) {
            fileHandles.set(parsed.docId, opened.handle);
          }
        } catch {
          // ignore
        }
      }
      return {
        filename: opened.filename,
        documentJson: loaded.documentJson,
        metadataJson: loaded.metadataJson,
        assetsBase64: loaded.assets,
      };
    },

    async openPackageBytes(filename: string, bytes: Uint8Array): Promise<OpenedPackageResult> {
      const engine = await getEngine();
      const loaded = await engine.loadEssaymapBytes(bytes);
      return {
        filename,
        documentJson: loaded.documentJson,
        metadataJson: loaded.metadataJson,
        assetsBase64: loaded.assets,
      };
    },

    async openExternalUrl(url: string): Promise<void> {
      if (typeof window !== "undefined") {
        window.open(url, "_blank", "noopener,noreferrer");
      }
    },

    autosaveMap: (payload) => storage.autosaveMap(payload),
    listRecoveries: () => storage.listRecoveries(),
    resolveRecovery: (docId, action) => storage.resolveRecovery(docId, action),
    listVersions: (docId) => storage.listVersions(docId),
    createVersion: (docId, documentJson, trigger, label) =>
      storage.createVersion(docId, documentJson, trigger, label),
    restoreVersion: (docId, versionId) => storage.restoreVersion(docId, versionId),
    listLibrary: () => storage.listLibrary(),
    addLibraryFolder: (folderPath) => storage.addLibraryFolder(folderPath),
    searchLibrary: (query) => storage.searchLibrary(query),
  };
}
