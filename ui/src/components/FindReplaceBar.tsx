import { t } from "../i18n";

export interface FindReplaceBarProps {
  query: string;
  replacement: string;
  matchCount: number;
  activeMatchIndex: number;
  onQueryChange: (value: string) => void;
  onReplacementChange: (value: string) => void;
  onPreviousMatch: () => void;
  onNextMatch: () => void;
  onReplaceCurrent: () => void;
  onReplaceAll: () => void;
  onClose: () => void;
}

export function FindReplaceBar({
  query,
  replacement,
  matchCount,
  activeMatchIndex,
  onQueryChange,
  onReplacementChange,
  onPreviousMatch,
  onNextMatch,
  onReplaceCurrent,
  onReplaceAll,
  onClose,
}: FindReplaceBarProps) {
  const statusText =
    matchCount > 0
      ? t("search.matchCounter", { current: activeMatchIndex + 1, total: matchCount })
      : t("search.noMatches");

  return (
    <div
      role="region"
      aria-label={t("search.findAndReplaceTitle")}
      className="find-replace-bar"
    >
      <label className="find-field">
        <span>{t("search.findTextLabel")}</span>
        <input
          type="text"
          value={query}
          onChange={(e) => onQueryChange(e.target.value)}
        />
      </label>

      <label className="find-field">
        <span>{t("search.replaceWithLabel")}</span>
        <input
          type="text"
          value={replacement}
          onChange={(e) => onReplacementChange(e.target.value)}
        />
      </label>

      <span className="find-counter" aria-live="polite">
        {statusText}
      </span>

      <div className="find-actions">
        <button type="button" onClick={onPreviousMatch} disabled={matchCount === 0}>
          {t("search.previousMatch")}
        </button>
        <button type="button" onClick={onNextMatch} disabled={matchCount === 0}>
          {t("search.nextMatch")}
        </button>
        <button type="button" onClick={onReplaceCurrent} disabled={matchCount === 0}>
          {t("search.replace")}
        </button>
        <button type="button" onClick={onReplaceAll} disabled={matchCount === 0}>
          {t("search.replaceAll")}
        </button>
        <button type="button" onClick={onClose}>
          {t("search.closeFind")}
        </button>
      </div>
    </div>
  );
}
