import { useEffect, useRef } from "react";
import { t } from "../i18n";
import type { NodeAttachmentModel } from "../state/mapState";

export interface ImageLightboxModalProps {
  attachment: NodeAttachmentModel;
  onClose: () => void;
}

export function ImageLightboxModal({ attachment, onClose }: ImageLightboxModalProps) {
  const closeButtonRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    closeButtonRef.current?.focus();

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onClose]);

  const altText = attachment.altText?.trim() ? attachment.altText : attachment.filename;

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="image-lightbox-title"
      className="modal-backdrop"
      onClick={(e) => {
        if (e.target === e.currentTarget) {
          onClose();
        }
      }}
    >
      <div className="modal-card lightbox-card">
        <div className="lightbox-header">
          <h2 id="image-lightbox-title" className="lightbox-title">
            {attachment.filename}
          </h2>
          <button
            ref={closeButtonRef}
            type="button"
            aria-label={t("dialogs.closeImageLightbox")}
            className="lightbox-close-button"
            onClick={onClose}
          >
            × {t("dialogs.close")}
          </button>
        </div>

        <div className="lightbox-body">
          <img
            src={attachment.previewUrl || "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw=="}
            alt={altText}
            className="lightbox-image"
          />
        </div>
      </div>
    </div>
  );
}
