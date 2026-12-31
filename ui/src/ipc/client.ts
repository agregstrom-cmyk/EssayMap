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

export interface EssayMapIpc {
  exportDocx: (payload: ExportDocxPayload) => Promise<ExportDocxResult>;
  openExternalUrl?: (url: string) => Promise<void>;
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
};
