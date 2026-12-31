import { t } from "../i18n";

export interface AboutLicencesModalProps {
  onClose: () => void;
}

export function AboutLicencesModal({ onClose }: AboutLicencesModalProps) {
  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="about-licences-title"
      className="modal-backdrop"
    >
      <div className="modal-card modal-card-wide">
        <h2 id="about-licences-title">{t("about.title")}</h2>
        <p>
          <strong>{t("about.versionHeading")}</strong>
        </p>
        <p>{t("about.offlineNotice")}</p>

        <div className="library-section">
          <h3>{t("about.appLicenceHeading")}</h3>
          <p>{t("about.mitSummary")}</p>
        </div>

        <div className="library-section">
          <h3>{t("about.thirdPartyHeading")}</h3>
          <p>{t("about.openDyslexicNotice")}</p>
          <p>{t("about.stackNotice")}</p>
        </div>

        <div className="modal-actions">
          <button type="button" onClick={onClose}>
            {t("dialogs.close")}
          </button>
        </div>
      </div>
    </div>
  );
}
