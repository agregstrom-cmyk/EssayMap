export const MAX_ATTACHMENT_BYTES = 26_214_400; // 25 MB
export const MIN_NODE_FONT_SIZE = 8;
export const MAX_NODE_FONT_SIZE = 72;

export interface CuratedIconDef {
  id: string;
  label: string;
  glyphPath: string;
}

/** Curated 16-icon WCAG-compliant built-in node icon set (mirrors Rust CURATED_ICONS). */
export const CURATED_ICONS: CuratedIconDef[] = [
  { id: "thesis", label: "Thesis / Question", glyphPath: "M12 2L2 7l10 5 10-5-10-5z" },
  { id: "argument", label: "Main Argument", glyphPath: "M4 6h16M4 12h16M4 18h10" },
  { id: "evidence", label: "Evidence / Data", glyphPath: "M4 18h16M6 15v-5m6 5V7m6 8v-3" },
  { id: "quotation", label: "Quotation", glyphPath: "M6 8h4v4H7l-1 4m8-8h4v4h-3l-1 4" },
  { id: "source", label: "Source / Book", glyphPath: "M4 4h12a2 2 0 012 2v14H6a2 2 0 01-2-2V4z" },
  { id: "counterargument", label: "Counterargument", glyphPath: "M7 7l10 10M17 7L7 17" },
  { id: "example", label: "Example", glyphPath: "M12 3a6 6 0 00-4 10.5V17h8v-3.5A6 6 0 0012 3z" },
  { id: "definition", label: "Definition", glyphPath: "M5 5h14v14H5zM8 9h8M8 13h5" },
  { id: "comparison", label: "Comparison", glyphPath: "M12 4v16M5 9l7-3 7 3M5 9l2 5H3l2-5zm14 0l2 5h-4l2-5z" },
  { id: "cause-effect", label: "Cause & Effect", glyphPath: "M4 12h14m-4-4l4 4-4 4" },
  { id: "key-point", label: "Key Point", glyphPath: "M12 3l2.9 5.9 6.5.9-4.7 4.6 1.1 6.5L12 17.8 6.2 20.9l1.1-6.5-4.7-4.6 6.5-.9L12 3z" },
  { id: "question", label: "Question Mark", glyphPath: "M9 9a3 3 0 116 0c0 2-3 2-3 4m0 4h.01" },
  { id: "warning", label: "Warning / Gap", glyphPath: "M12 3L2 20h20L12 3zm0 7v4m0 3h.01" },
  { id: "verified", label: "Verified / Tick", glyphPath: "M5 13l4 4L19 7" },
  { id: "timeline", label: "Timeline / Clock", glyphPath: "M12 4a8 8 0 100 16 8 8 0 000-16zm0 4v4l3 2" },
  { id: "note", label: "Note / Idea", glyphPath: "M5 4h14v12l-4 4H5V4z" },
];

export function getCuratedIcon(iconId: string | null | undefined): CuratedIconDef | undefined {
  if (!iconId) {
    return undefined;
  }
  return CURATED_ICONS.find((icon) => icon.id === iconId);
}

export function validateExternalUrl(rawUrl: string): { valid: boolean; normalised: string } {
  const trimmed = rawUrl.trim();
  if (!trimmed || /[\s\u0000-\u001F]/.test(trimmed)) {
    return { valid: false, normalised: trimmed };
  }
  const lower = trimmed.toLowerCase();
  const hasAllowedScheme =
    (lower.startsWith("https://") && trimmed.length > "https://".length) ||
    (lower.startsWith("http://") && trimmed.length > "http://".length) ||
    (lower.startsWith("mailto:") && trimmed.length > "mailto:".length);
  return { valid: hasAllowedScheme, normalised: trimmed };
}

export function sanitiseAttachmentFilename(raw: string): string {
  const cleaned = raw.replace(/\0/g, "");
  const segments = cleaned.split(/[\\/]/).filter((s) => s.length > 0 && s !== "." && s !== "..");
  const base = (segments[segments.length - 1] ?? "attachment").replace(/\.\./g, "").replace(/:/g, "").trim();
  return base.length > 0 ? base : "attachment";
}
