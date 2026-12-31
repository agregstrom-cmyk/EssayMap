// Typed IPC client contract (M1 TDD stub).

export interface ExportDocxResult {
  success: boolean;
  outputPath?: string;
  message: string;
}

export interface EssayMapIpc {
  exportDocx: (payload: {
    title: string;
    documentJson: string;
    applyMapFont: boolean;
    level4Mode: "multilevelList" | "headings";
  }) => Promise<ExportDocxResult>;
}

export const defaultIpc: EssayMapIpc = {
  async exportDocx() {
    throw new Error("M1 TDD: implement defaultIpc.exportDocx after Red-phase verification");
  },
};
