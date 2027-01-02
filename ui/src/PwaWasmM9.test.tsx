import { describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import App from "./App";
import { createInitialEssayMap } from "./state/mapState";
import { createPwaStorage } from "./pwa/pwaStorage";
import {
  openBinaryFile,
  registerLaunchQueueHandler,
  saveBinaryFile,
  type FileSystemFileHandleLike,
} from "./pwa/fileIO";
import { createWasmIpc } from "./pwa/wasmIpc";
import type { WasmEngineBridge } from "./pwa/wasmBridge";
import { registerServiceWorker } from "./pwa/registerSw";
import { openRibbonTab } from "./test/ribbonHelper";

function createMockWasmEngine(): WasmEngineBridge {
  return {
    packageToEssaymapBytes: vi.fn(async (documentJson: string) => {
      return new TextEncoder().encode(`ESSAYMAP_ZIP:${documentJson}`);
    }),
    loadEssaymapBytes: vi.fn(async (bytes: Uint8Array) => {
      const text = new TextDecoder().decode(bytes);
      const docJson = text.startsWith("ESSAYMAP_ZIP:")
        ? text.slice("ESSAYMAP_ZIP:".length)
        : text;
      return {
        documentJson: docJson,
        metadataJson: JSON.stringify({ title: "Loaded from package" }),
        assets: {},
      };
    }),
    exportDocxBytes: vi.fn(async () => ({
      bytes: new Uint8Array([0x50, 0x4b, 0x03, 0x04]),
      warnings: ["Image missing.png omitted"],
      summary: "Exported 2 nodes to Word (.docx) with 1 warning(s).",
    })),
    exportStructuredText: vi.fn(async (format) => ({
      content: format === "markdown" ? "# Essay\n" : "<opml version=\"2.0\"/>",
      warnings: [],
      summary: `Exported ${format} successfully.`,
    })),
    exportPngBytes: vi.fn(async () => ({
      bytes: new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
      warnings: [],
      summary: "Exported PNG at 2x successfully.",
    })),
    importDocument: vi.fn(async (_format, _filename, content) => content),
    validateDocument: vi.fn(async () => true),
  };
}

describe("M9 Offline PWA + WebAssembly Bridge", () => {
  it("M9-UI-01: pwaStorage persists autosaves and resolves crash recoveries cleanly", async () => {
    const storage = createPwaStorage({ useMemoryOnly: true });
    const doc = createInitialEssayMap("Climate Essay");
    const docJson = JSON.stringify(doc);

    const saveRes = await storage.autosaveMap({
      docId: "doc_climate",
      title: "Climate Essay",
      documentJson: docJson,
    });
    expect(saveRes.status).toBe("saved");
    expect(saveRes.savedAt).toBeTruthy();

    await storage.recordPendingRecovery({
      docId: "doc_climate",
      title: "Climate Essay",
      savedAt: new Date().toISOString(),
      documentJson: docJson,
    });

    const recoveries = await storage.listRecoveries();
    expect(recoveries).toHaveLength(1);
    expect(recoveries[0].docId).toBe("doc_climate");

    await storage.resolveRecovery("doc_climate", "accept");
    expect(await storage.listRecoveries()).toHaveLength(0);
  });

  it("M9-UI-02: pwaStorage persists version history and creates automatic preRestore snapshot", async () => {
    const storage = createPwaStorage({ useMemoryOnly: true });
    const docV1 = createInitialEssayMap("Draft One");
    const docV2 = createInitialEssayMap("Draft Two");

    const v1 = await storage.createVersion(
      "doc_1",
      JSON.stringify(docV1),
      "manual",
      "First outline",
    );
    expect(v1.label).toBe("First outline");
    expect(v1.nodeCount).toBe(1);

    await storage.autosaveMap({
      docId: "doc_1",
      title: "Draft Two",
      documentJson: JSON.stringify(docV2),
    });

    const restored = await storage.restoreVersion("doc_1", v1.versionId);
    expect(restored.documentJson).toBe(JSON.stringify(docV1));

    const versions = await storage.listVersions("doc_1");
    expect(versions.length).toBeGreaterThanOrEqual(2);
    expect(versions.some((v) => v.trigger === "preRestore")).toBe(true);
  });

  it("M9-UI-03: pwaStorage lists saved maps, recents, and runs offline full-text library search", async () => {
    const storage = createPwaStorage({ useMemoryOnly: true });
    const docA = createInitialEssayMap("Renaissance Art");
    const docB = createInitialEssayMap("Quantum Mechanics");

    await storage.autosaveMap({
      docId: "doc_a",
      title: "Renaissance Art",
      documentJson: JSON.stringify(docA),
    });
    await storage.autosaveMap({
      docId: "doc_b",
      title: "Quantum Mechanics",
      documentJson: JSON.stringify(docB),
    });

    const listing = await storage.listLibrary();
    expect(listing.maps).toHaveLength(2);
    expect(listing.recents[0].docId).toBe("doc_b");

    const results = await storage.searchLibrary("renaissance");
    expect(results).toHaveLength(1);
    expect(results[0].docId).toBe("doc_a");
    expect(results[0].snippet.toLowerCase()).toContain("renaissance");
  });

  it("M9-UI-04: fileIO saves via File System Access API (reusing handle) and falls back to Blob download", async () => {
    const writtenChunks: Uint8Array[] = [];
    const mockWritable = {
      write: vi.fn(async (data: Uint8Array | Blob) => {
        if (data instanceof Uint8Array) {
          writtenChunks.push(data);
        }
      }),
      close: vi.fn(async () => {}),
    };
    const mockHandle: FileSystemFileHandleLike = {
      name: "Essay.essaymap",
      createWritable: vi.fn(async () => mockWritable),
      getFile: vi.fn(async () => new File(["x"], "Essay.essaymap")),
    };
    const showSaveFilePicker = vi.fn(async () => mockHandle);

    const payload = new Uint8Array([1, 2, 3, 4]);
    const first = await saveBinaryFile({
      suggestedName: "Essay.essaymap",
      mimeType: "application/vnd.essaymap+zip",
      extension: ".essaymap",
      description: "EssayMap Document",
      bytes: payload,
      fsaWindow: { showSaveFilePicker },
    });
    expect(first.filename).toBe("Essay.essaymap");
    expect(first.handle).toBe(mockHandle);
    expect(showSaveFilePicker).toHaveBeenCalledTimes(1);

    // Second save reuses existing handle without prompting picker again.
    await saveBinaryFile({
      suggestedName: "Essay.essaymap",
      mimeType: "application/vnd.essaymap+zip",
      extension: ".essaymap",
      description: "EssayMap Document",
      bytes: payload,
      existingHandle: first.handle,
      fsaWindow: { showSaveFilePicker },
    });
    expect(showSaveFilePicker).toHaveBeenCalledTimes(1);
    expect(writtenChunks).toHaveLength(2);

    // Fallback path when File System Access API is unavailable.
    const createObjectURL = vi.fn(() => "blob:essaymap-fallback");
    const revokeObjectURL = vi.fn();
    const clickSpy = vi
      .spyOn(HTMLAnchorElement.prototype, "click")
      .mockImplementation(() => {});
    const fallback = await saveBinaryFile({
      suggestedName: "Essay.docx",
      mimeType:
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
      extension: ".docx",
      description: "Word Document",
      bytes: payload,
      fsaWindow: {},
      urlApi: { createObjectURL, revokeObjectURL },
    });
    expect(fallback.filename).toBe("Essay.docx");
    expect(createObjectURL).toHaveBeenCalledTimes(1);
    expect(clickSpy).toHaveBeenCalledTimes(1);
    clickSpy.mockRestore();
  });

  it("M9-UI-05: fileIO opens .essaymap via showOpenFilePicker and handles Edge launchQueue", async () => {
    const fileBytes = new Uint8Array([80, 75, 3, 4]);
    const mockFile = {
      name: "Opened.essaymap",
      arrayBuffer: vi.fn(async () => fileBytes.buffer.slice(0)),
    } as unknown as File;
    const mockHandle: FileSystemFileHandleLike = {
      name: "Opened.essaymap",
      getFile: vi.fn(async () => mockFile),
      createWritable: vi.fn(),
    };
    const showOpenFilePicker = vi.fn(async () => [mockHandle]);

    const opened = await openBinaryFile({
      extension: ".essaymap",
      mimeType: "application/vnd.essaymap+zip",
      description: "EssayMap Document",
      fsaWindow: { showOpenFilePicker },
    });
    expect(opened?.filename).toBe("Opened.essaymap");
    expect(opened?.bytes).toEqual(fileBytes);
    expect(opened?.handle).toBe(mockHandle);

    // Edge launchQueue consumer opens files double-clicked in Windows Explorer.
    let consumerFn:
      | ((params: { files: FileSystemFileHandleLike[] }) => void)
      | undefined;
    const mockLaunchQueue = {
      setConsumer: vi.fn(
        (cb: (params: { files: FileSystemFileHandleLike[] }) => void) => {
          consumerFn = cb;
        },
      ),
    };
    const onOpened = vi.fn();
    registerLaunchQueueHandler(onOpened, mockLaunchQueue);
    expect(mockLaunchQueue.setConsumer).toHaveBeenCalledTimes(1);
    consumerFn?.({ files: [mockHandle] });
    await waitFor(() => {
      expect(onOpened).toHaveBeenCalledWith(
        expect.objectContaining({ filename: "Opened.essaymap" }),
      );
    });
  });

  it("M9-UI-06: createWasmIpc routes exports, autosave, versions, and search through WASM + pwaStorage + fileIO", async () => {
    const engine = createMockWasmEngine();
    const storage = createPwaStorage({ useMemoryOnly: true });
    const saveFile = vi.fn(async (opts: { suggestedName: string }) => ({
      filename: opts.suggestedName,
    }));

    const ipc = createWasmIpc({
      loadEngine: async () => engine,
      storage,
      saveFile,
    });

    const doc = createInitialEssayMap("History Paper");
    const docJson = JSON.stringify(doc);

    const docxRes = await ipc.exportDocx({
      title: "History Paper",
      documentJson: docJson,
      applyMapFont: false,
      level4Mode: "multilevelList",
      includeImages: true,
    });
    expect(docxRes.success).toBe(true);
    expect(docxRes.warnings).toEqual(["Image missing.png omitted"]);
    expect(engine.exportDocxBytes).toHaveBeenCalledTimes(1);
    expect(saveFile).toHaveBeenCalledWith(
      expect.objectContaining({ suggestedName: "History Paper.docx" }),
    );

    const mdRes = await ipc.exportStructured!({
      format: "markdown",
      title: "History Paper",
      documentJson: docJson,
      includeNotes: true,
      includeDetached: false,
    });
    expect(mdRes.success).toBe(true);
    expect(engine.exportStructuredText).toHaveBeenCalledTimes(1);

    const pngRes = await ipc.exportPng!({
      title: "History Paper",
      documentJson: docJson,
      scale: 2,
      transparentBackground: true,
    });
    expect(pngRes.success).toBe(true);
    expect(engine.exportPngBytes).toHaveBeenCalledTimes(1);

    await ipc.autosaveMap!({
      docId: "doc_hist",
      title: "History Paper",
      documentJson: docJson,
    });
    const hits = await ipc.searchLibrary!("history");
    expect(hits).toHaveLength(1);
  });

  it("M9-UI-07: File Ribbon Open .essaymap and Save .essaymap actions work with accessible announcements", async () => {
    const user = userEvent.setup();
    const loadedDoc = createInitialEssayMap("Imported From Disk");
    const savePackage = vi.fn(async () => ({
      success: true,
      filename: "Untitled essay.essaymap",
      message: 'Saved "Untitled essay.essaymap" locally.',
    }));
    const openPackage = vi.fn(async () => ({
      filename: "Imported From Disk.essaymap",
      documentJson: JSON.stringify(loadedDoc),
    }));

    const ipc = createWasmIpc({
      loadEngine: async () => createMockWasmEngine(),
      storage: createPwaStorage({ useMemoryOnly: true }),
    });
    ipc.savePackage = savePackage;
    ipc.openPackage = openPackage;

    render(<App ipc={ipc} />);
    await openRibbonTab(user, "File");

    const saveBtn = screen.getByRole("button", { name: /save \.essaymap/i });
    await user.click(saveBtn);
    await waitFor(() => {
      expect(savePackage).toHaveBeenCalledTimes(1);
      expect(screen.getByRole("status")).toHaveTextContent(/saved/i);
    });

    const openBtn = screen.getByRole("button", { name: /open \.essaymap/i });
    await user.click(openBtn);
    await waitFor(() => {
      expect(openPackage).toHaveBeenCalledTimes(1);
      expect(screen.getByText("Imported From Disk")).toBeInTheDocument();
    });
  });

  it("M9-UI-08: registerServiceWorker registers same-origin ./sw.js without external network calls", async () => {
    const register = vi.fn(async () => ({ scope: "./" }));
    const registered = await registerServiceWorker({
      serviceWorker: { register } as unknown as ServiceWorkerContainer,
      isSecureContext: true,
    });
    expect(registered).toBe(true);
    expect(register).toHaveBeenCalledWith("./sw.js", { scope: "./" });

    const skipped = await registerServiceWorker({
      serviceWorker: undefined,
      isSecureContext: false,
    });
    expect(skipped).toBe(false);
  });
});
