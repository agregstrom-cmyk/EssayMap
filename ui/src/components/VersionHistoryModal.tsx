import { useState } from "react";
import { t } from "../i18n";
import type { VersionSummary } from "../ipc/client";

export interface VersionHistoryModalProps {
  versions: VersionSummary[];
  onSaveVersion: (label: string) => void;
  onRestoreVersion: (version: VersionSummary) => void;
  onOpenVersionAsNewMap: (version: VersionSummary) => void;
  onClose: () => void;
}

export function VersionHistoryModal({
  versions,
  onSaveVersion,
  onRestoreVersion,
  onOpenVersionAsNewMap,
  onClose,
}: VersionHistoryModalProps) {
  const [labelDraft, setLabelDraft] = useState("");

  const handleSave = () => {
    onSaveVersion(labelDraft.trim());
    setLabelDraft("");
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="version-history-title"
      className="modal-backdrop"
    >
      <div className="modal-card modal-card-wide">
        <h2 id="version-history-title">{t("versions.title")}</h2>

        <div className="version-create-row">
          <label className="inspector-field">
            <span>{t("versions.labelField")}</span>
            <input
              type="text"
              value={labelDraft}
              onChange={(e) => setLabelDraft(e.target.value)}
            />
          </label>
          <button type="button" onClick={handleSave}>
            {t("versions.saveVersion")}
          </button>
        </div>

        {versions.length === 0 ? (
          <p>{t("versions.emptyState")}</p>
        ) : (
          <ul className="version-list">
            {versions.map((ver) => (
              <li key={ver.versionId} className="version-item">
                <div className="version-meta">
                  <strong>{ver.label || ver.trigger}</strong>
                  <span>{ver.timestamp}</span>
                  <span>{t("statusBar.nodeCount", { count: ver.nodeCount })}</span>
                </div>
                <div className="version-actions">
                  <button type="button" onClick={() => onOpenVersionAsNewMap(ver)}>
                    {t("versions.openAsNewMap")}
                  </button>
                  <button type="button" onClick={() => onRestoreVersion(ver)}>
                    {t("versions.restore")}
                  </button>
                </div>
              </li>
            ))}
          </ul>
        )}

        <div className="modal-actions">
          <button type="button" onClick={onClose}>
            {t("dialogs.close")}
          </button>
        </div>
      </div>
    </div>
  );
}
