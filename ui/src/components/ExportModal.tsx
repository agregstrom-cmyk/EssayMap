import { useState } from "react";
import { t } from "../i18n";
import type {
  ExportDocxPayload,
  ExportDocxResult,
  ExportPngPayload,
  ExportStructuredPayload,
} from "../ipc/client";

export type ExportFormat = "docx" | "markdown" | "opml" | "png";

export interface ExportModalProps {
  title: string;
  selectedNodeId: string;
  onExportDocx: (options: Omit<ExportDocxPayload, "title" | "documentJson">) => Promise<ExportDocxResult>;
  onExportStructured: (
    options: Omit<ExportStructuredPayload, "title" | "documentJson">,
  ) => Promise<ExportDocxResult>;
  onExportPng: (options: Omit<ExportPngPayload, "title" | "documentJson">) => Promise<ExportDocxResult>;
  onClose: () => void;
}

export function ExportModal({
  selectedNodeId,
  onExportDocx,
  onExportStructured,
  onExportPng,
  onClose,
}: ExportModalProps) {
  const [format, setFormat] = useState<ExportFormat>("docx");
  const [preset, setPreset] = useState<"essayOutline" | "bulletPlan" | "selectedBranch">(
    "essayOutline",
  );
  const [level4Mode, setLevel4Mode] = useState<"multilevelList" | "headings">("multilevelList");
  const [applyMapFont, setApplyMapFont] = useState<boolean>(false);
  const [includeNotes, setIncludeNotes] = useState<boolean>(false);
  const [includeImages, setIncludeImages] = useState<boolean>(false);
  const [includeCrossLinks, setIncludeCrossLinks] = useState<boolean>(false);
  const [includeDetached, setIncludeDetached] = useState<boolean>(false);
  const [includeTagsAndIcons, setIncludeTagsAndIcons] = useState<boolean>(false);
  const [pngScale, setPngScale] = useState<1 | 2 | 3>(1);
  const [transparentBackground, setTransparentBackground] = useState<boolean>(false);
  const [result, setResult] = useState<ExportDocxResult | null>(null);

  const handleRunExport = async () => {
    if (format === "docx") {
      const res = await onExportDocx({
        preset,
        ...(preset === "selectedBranch" ? { selectedBranchNodeId: selectedNodeId } : {}),
        level4Mode,
        applyMapFont,
        includeNotes,
        includeImages,
        includeCrossLinks,
        includeDetached,
        includeTagsAndIcons,
      });
      setResult(res);
    } else if (format === "markdown" || format === "opml") {
      const res = await onExportStructured({
        format,
        includeNotes,
        includeDetached,
        includeCrossLinks,
        includeTagsAndIcons,
      });
      setResult(res);
    } else {
      const res = await onExportPng({
        scale: pngScale,
        transparentBackground,
      });
      setResult(res);
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="export-modal-title"
      className="modal-backdrop"
    >
      <div className="modal-card modal-card-wide">
        <h2 id="export-modal-title">{t("exportDialog.title")}</h2>

        <label className="inspector-field">
          <span>{t("exportDialog.formatLabel")}</span>
          <select value={format} onChange={(e) => setFormat(e.target.value as ExportFormat)}>
            <option value="docx">{t("exportDialog.formatDocx")}</option>
            <option value="markdown">{t("exportDialog.formatMarkdown")}</option>
            <option value="opml">{t("exportDialog.formatOpml")}</option>
            <option value="png">{t("exportDialog.formatPng")}</option>
          </select>
        </label>

        {format === "docx" && (
          <>
            <label className="inspector-field">
              <span>{t("exportDialog.presetLabel")}</span>
              <select
                value={preset}
                onChange={(e) =>
                  setPreset(
                    e.target.value as "essayOutline" | "bulletPlan" | "selectedBranch",
                  )
                }
              >
                <option value="essayOutline">{t("exportDialog.presetEssayOutline")}</option>
                <option value="bulletPlan">{t("exportDialog.presetBulletPlan")}</option>
                <option value="selectedBranch">{t("exportDialog.presetSelectedBranch")}</option>
              </select>
            </label>

            <label className="inspector-field">
              <span>{t("exportDialog.level4Label")}</span>
              <select
                value={level4Mode}
                onChange={(e) =>
                  setLevel4Mode(e.target.value as "multilevelList" | "headings")
                }
              >
                <option value="multilevelList">{t("exportDialog.level4List")}</option>
                <option value="headings">{t("exportDialog.level4Headings")}</option>
              </select>
            </label>

            <label className="checkbox-field">
              <input
                type="checkbox"
                checked={applyMapFont}
                onChange={(e) => setApplyMapFont(e.target.checked)}
              />
              <span>{t("exportDialog.applyMapFont")}</span>
            </label>

            <label className="checkbox-field">
              <input
                type="checkbox"
                checked={includeImages}
                onChange={(e) => setIncludeImages(e.target.checked)}
              />
              <span>{t("exportDialog.includeImages")}</span>
            </label>
          </>
        )}

        {(format === "docx" || format === "markdown" || format === "opml") && (
          <>
            <label className="checkbox-field">
              <input
                type="checkbox"
                checked={includeNotes}
                onChange={(e) => setIncludeNotes(e.target.checked)}
              />
              <span>{t("exportDialog.includeNotes")}</span>
            </label>

            <label className="checkbox-field">
              <input
                type="checkbox"
                checked={includeDetached}
                onChange={(e) => setIncludeDetached(e.target.checked)}
              />
              <span>{t("exportDialog.includeDetached")}</span>
            </label>
          </>
        )}

        {(format === "docx" || format === "markdown") && (
          <>
            <label className="checkbox-field">
              <input
                type="checkbox"
                checked={includeCrossLinks}
                onChange={(e) => setIncludeCrossLinks(e.target.checked)}
              />
              <span>{t("exportDialog.includeCrossLinks")}</span>
            </label>

            <label className="checkbox-field">
              <input
                type="checkbox"
                checked={includeTagsAndIcons}
                onChange={(e) => setIncludeTagsAndIcons(e.target.checked)}
              />
              <span>{t("exportDialog.includeTagsAndIcons")}</span>
            </label>
          </>
        )}

        {format === "png" && (
          <>
            <label className="inspector-field">
              <span>{t("exportDialog.pngScaleLabel")}</span>
              <select
                value={String(pngScale)}
                onChange={(e) => setPngScale(Number(e.target.value) as 1 | 2 | 3)}
              >
                <option value="1">1×</option>
                <option value="2">2×</option>
                <option value="3">3×</option>
              </select>
            </label>

            <label className="checkbox-field">
              <input
                type="checkbox"
                checked={transparentBackground}
                onChange={(e) => setTransparentBackground(e.target.checked)}
              />
              <span>{t("exportDialog.transparentBackground")}</span>
            </label>
          </>
        )}

        {result && (
          <div className="export-report">
            <p role="status">{result.message}</p>
            {result.warnings && result.warnings.length > 0 && (
              <div role="alert" className="inspector-alert">
                <ul>
                  {result.warnings.map((warn, idx) => (
                    <li key={idx}>{warn}</li>
                  ))}
                </ul>
              </div>
            )}
          </div>
        )}

        <div className="modal-actions">
          <button type="button" onClick={onClose}>
            {t("dialogs.close")}
          </button>
          <button type="button" onClick={() => void handleRunExport()}>
            {t("exportDialog.runExport")}
          </button>
        </div>
      </div>
    </div>
  );
}
