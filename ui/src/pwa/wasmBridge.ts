export interface LoadedEssaymapPackage {
  documentJson: string;
  metadataJson: string;
  assets: Record<string, string>;
}

export interface WasmBinaryExportResult {
  bytes: Uint8Array;
  warnings: string[];
  summary: string;
}

export interface WasmTextExportResult {
  content: string;
  warnings: string[];
  summary: string;
}

export interface WasmEngineBridge {
  packageToEssaymapBytes(
    documentJson: string,
    assetsBase64?: Record<string, string>,
  ): Promise<Uint8Array>;
  loadEssaymapBytes(bytes: Uint8Array): Promise<LoadedEssaymapPackage>;
  exportDocxBytes(
    documentJson: string,
    optionsJson: string,
    assetsBase64?: Record<string, string>,
  ): Promise<WasmBinaryExportResult>;
  exportStructuredText(
    format: "markdown" | "opml",
    documentJson: string,
    optionsJson: string,
  ): Promise<WasmTextExportResult>;
  exportPngBytes(
    documentJson: string,
    optionsJson: string,
  ): Promise<WasmBinaryExportResult>;
  importDocument(
    format: "json" | "opml" | "markdown" | "text",
    filename: string,
    content: string,
  ): Promise<string>;
  validateDocument(documentJson: string): Promise<boolean>;
}

interface RawWasmModule {
  default: (moduleOrPath?: unknown) => Promise<unknown>;
  validate_document: (documentJson: string) => boolean;
  package_to_essaymap_bytes: (documentJson: string, assetsJson: string) => Uint8Array;
  load_essaymap_bytes: (bytes: Uint8Array) => string;
  export_docx_json: (documentJson: string, optionsJson: string, assetsJson: string) => string;
  export_structured_json: (format: string, documentJson: string, optionsJson: string) => string;
  export_png_json: (documentJson: string, optionsJson: string) => string;
  import_document: (format: string, filename: string, content: string) => string;
}

function base64ToUint8Array(b64: string): Uint8Array {
  const binary = atob(b64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}

let cachedEnginePromise: Promise<WasmEngineBridge> | null = null;

export async function loadWasmEngine(): Promise<WasmEngineBridge> {
  if (cachedEnginePromise) {
    return cachedEnginePromise;
  }

  cachedEnginePromise = (async (): Promise<WasmEngineBridge> => {
    const baseHref =
      typeof window !== "undefined" && window.location ? window.location.href : "http://localhost/";
    const wasmJsUrl = new URL("./wasm-pkg/essaymap_wasm.js", baseHref).href;
    const raw = (await import(/* @vite-ignore */ wasmJsUrl)) as RawWasmModule;
    await raw.default();

    const bridge: WasmEngineBridge = {
      async packageToEssaymapBytes(documentJson, assetsBase64 = {}) {
        return raw.package_to_essaymap_bytes(documentJson, JSON.stringify(assetsBase64));
      },
      async loadEssaymapBytes(bytes) {
        const parsed = JSON.parse(raw.load_essaymap_bytes(bytes)) as {
          documentJson: string;
          metadataJson: string;
          assetsBase64?: Record<string, string>;
        };
        return {
          documentJson: parsed.documentJson,
          metadataJson: parsed.metadataJson,
          assets: parsed.assetsBase64 ?? {},
        };
      },
      async exportDocxBytes(documentJson, optionsJson, assetsBase64 = {}) {
        const parsed = JSON.parse(
          raw.export_docx_json(documentJson, optionsJson, JSON.stringify(assetsBase64)),
        ) as {
          bytesBase64: string;
          warnings: string[];
          summary: string;
        };
        return {
          bytes: base64ToUint8Array(parsed.bytesBase64),
          warnings: parsed.warnings ?? [],
          summary: parsed.summary,
        };
      },
      async exportStructuredText(format, documentJson, optionsJson) {
        const parsed = JSON.parse(
          raw.export_structured_json(format, documentJson, optionsJson),
        ) as {
          content: string;
          warnings: string[];
          summary: string;
        };
        return {
          content: parsed.content,
          warnings: parsed.warnings ?? [],
          summary: parsed.summary,
        };
      },
      async exportPngBytes(documentJson, optionsJson) {
        const parsed = JSON.parse(raw.export_png_json(documentJson, optionsJson)) as {
          bytesBase64: string;
          warnings: string[];
          summary: string;
        };
        return {
          bytes: base64ToUint8Array(parsed.bytesBase64),
          warnings: parsed.warnings ?? [],
          summary: parsed.summary,
        };
      },
      async importDocument(format, filename, content) {
        return raw.import_document(format, filename, content);
      },
      async validateDocument(documentJson) {
        return raw.validate_document(documentJson);
      },
    };
    return bridge;
  })().catch((err) => {
    cachedEnginePromise = null;
    throw err;
  });

  return cachedEnginePromise;
}
