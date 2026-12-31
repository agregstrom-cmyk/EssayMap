import { useState } from "react";
import { t } from "../i18n";
import type { LibraryEntry, LibraryListing, LibrarySearchResult } from "../ipc/client";

export interface MapLibraryModalProps {
  listing: LibraryListing;
  searchResults: LibrarySearchResult[];
  onAddFolder: (folderPath: string) => void;
  onSearchLibrary: (query: string) => void;
  onOpenMapEntry: (entry: LibraryEntry) => void;
  onOpenSearchResult: (result: LibrarySearchResult) => void;
  onClose: () => void;
}

export function MapLibraryModal({
  listing,
  searchResults,
  onAddFolder,
  onSearchLibrary,
  onOpenMapEntry,
  onOpenSearchResult,
  onClose,
}: MapLibraryModalProps) {
  const [folderDraft, setFolderDraft] = useState("");
  const [searchDraft, setSearchDraft] = useState("");

  const handleAddFolder = () => {
    const trimmed = folderDraft.trim();
    if (!trimmed) {
      return;
    }
    onAddFolder(trimmed);
    setFolderDraft("");
  };

  const handleSearch = () => {
    onSearchLibrary(searchDraft.trim());
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="map-library-title"
      className="modal-backdrop"
    >
      <div className="modal-card modal-card-wide">
        <h2 id="map-library-title">{t("tabs.mapLibrary")}</h2>

        <div className="library-section">
          <h3>{t("library.foldersHeading")}</h3>
          <p className="library-folder-path">{listing.defaultFolder}</p>
          {listing.customFolders.map((folder) => (
            <p key={folder} className="library-folder-path">
              {folder}
            </p>
          ))}
          <div className="library-input-row">
            <label className="inspector-field">
              <span>{t("library.addFolderLabel")}</span>
              <input
                type="text"
                value={folderDraft}
                onChange={(e) => setFolderDraft(e.target.value)}
              />
            </label>
            <button type="button" onClick={handleAddFolder}>
              {t("library.addFolderButton")}
            </button>
          </div>
        </div>

        <div className="library-section">
          <h3>{t("library.searchHeading")}</h3>
          <div className="library-input-row">
            <label className="inspector-field">
              <span>{t("library.searchLabel")}</span>
              <input
                type="text"
                value={searchDraft}
                onChange={(e) => setSearchDraft(e.target.value)}
              />
            </label>
            <button type="button" onClick={handleSearch}>
              {t("library.searchButton")}
            </button>
          </div>
          {searchResults.length > 0 && (
            <ul className="library-list">
              {searchResults.map((hit) => (
                <li key={`${hit.path}-${hit.nodeId}`} className="library-item">
                  <div className="library-item-info">
                    <strong>{hit.title}</strong>
                    <span>{hit.snippet}</span>
                  </div>
                  <button type="button" onClick={() => onOpenSearchResult(hit)}>
                    {t("library.openSearchResult")}
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>

        <div className="library-section">
          <h3>{t("library.mapsHeading")}</h3>
          {listing.maps.length === 0 ? (
            <p>{t("library.emptyMaps")}</p>
          ) : (
            <ul className="library-list">
              {listing.maps.map((entry) => (
                <li key={entry.path} className="library-item">
                  <div className="library-item-info">
                    <strong>{entry.title}</strong>
                    <span>{entry.path}</span>
                    <span>{t("statusBar.nodeCount", { count: entry.nodeCount })}</span>
                  </div>
                  <button type="button" onClick={() => onOpenMapEntry(entry)}>
                    {t("ribbon.openMap")}
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>

        {listing.recents.length > 0 && (
          <div className="library-section">
            <h3>{t("library.recentsHeading")}</h3>
            <ul className="library-list">
              {listing.recents.map((entry) => (
                <li key={`recent-${entry.path}`} className="library-item">
                  <div className="library-item-info">
                    <strong>{entry.title}</strong>
                    <span>{entry.path}</span>
                  </div>
                  <button type="button" onClick={() => onOpenMapEntry(entry)}>
                    {t("ribbon.openMap")}
                  </button>
                </li>
              ))}
            </ul>
          </div>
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
