import { useState, type ChangeEvent } from "react";
import { t } from "../i18n";
import { importTextFileByName } from "../state/importers";
import type { MapDocumentModel } from "../state/mapState";

export interface ImportModalProps {
  onImportDocument: (doc: MapDocumentModel) => void;
  onClose: () => void;
}

function readFileAsText(file: File): Promise<string> {
  if (typeof file.text === "function") {
    return file.text();
  }
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result ?? ""));
    reader.onerror = () => reject(new Error("Read error"));
    reader.readAsText(file);
  });
}

export function ImportModal({ onImportDocument, onClose }: ImportModalProps) {
  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [cachedText, setCachedText] = useState<string | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  const handleFileChange = (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0] ?? null;
    setSelectedFile(file);
    setCachedText(null);
    setErrorMessage(null);
    if (file) {
      void readFileAsText(file).then((text) => {
        setCachedText(text);
      });
    }
  };

  const handleImport = async () => {
    if (!selectedFile) {
      setErrorMessage(t("importDialog.noFileSelected"));
      return;
    }

    const rawText = cachedText ?? (await readFileAsText(selectedFile));
    const outcome = importTextFileByName(rawText, selectedFile.name);
    if (!outcome.ok) {
      setErrorMessage(outcome.error);
      return;
    }

    onImportDocument(outcome.document);
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="import-modal-title"
      className="modal-backdrop"
    >
      <div className="modal-card">
        <h2 id="import-modal-title">{t("importDialog.title")}</h2>
        <p>{t("importDialog.description")}</p>

        <label className="inspector-field">
          <span>{t("importDialog.chooseFileLabel")}</span>
          <input
            type="file"
            accept=".json,.opml,.xml,.md,.markdown,.txt"
            onChange={handleFileChange}
          />
        </label>

        {errorMessage && (
          <div role="alert" className="inspector-alert">
            {errorMessage}
          </div>
        )}

        <div className="modal-actions">
          <button type="button" onClick={onClose}>
            {t("dialogs.cancel")}
          </button>
          <button type="button" onClick={() => void handleImport()}>
            {t("importDialog.importButton")}
          </button>
        </div>
      </div>
    </div>
  );
}
