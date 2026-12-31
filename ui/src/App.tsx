import type { EssayMapIpc } from "./ipc/client";
import { t } from "./i18n";

export interface AppProps {
  ipc?: EssayMapIpc;
}

export function App(_props: AppProps = {}) {
  return (
    <div className="essaymap-shell">
      <header aria-label={t("a11y.ribbonLabel")}>
        <h1>{t("ribbon.appTitle")}</h1>
        <div role="toolbar" aria-label={t("a11y.ribbonLabel")}>
          <button type="button">{t("ribbon.tabFile")}</button>
          <button type="button">{t("ribbon.tabHome")}</button>
          <button type="button">{t("ribbon.tabInsert")}</button>
          <button type="button">{t("ribbon.tabView")}</button>
          <button type="button">{t("ribbon.tabExport")}</button>
        </div>
      </header>

      <div className="essaymap-body">
        <nav aria-label={t("tabs.openMapsLabel")}>
          <button type="button">{t("tabs.mapLibrary")}</button>
        </nav>

        <main aria-label={t("a11y.workspaceLabel")}>
          <p>{t("statusBar.viewMap")}</p>
        </main>

        <aside aria-label={t("inspector.panelTitle")}>
          <h2>{t("inspector.panelTitle")}</h2>
        </aside>
      </div>

      <footer aria-label={t("a11y.statusBarLabel")}>
        <span role="status" aria-live="polite">
          {t("statusBar.saved")}
        </span>
      </footer>
    </div>
  );
}
