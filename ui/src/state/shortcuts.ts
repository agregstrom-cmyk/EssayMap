export type ShortcutContext = "global" | "mapView" | "outlineView";

export type ShortcutAction =
  | "newMap"
  | "openMap"
  | "saveMap"
  | "closeTab"
  | "nextTab"
  | "previousTab"
  | "toggleView"
  | "zoomIn"
  | "zoomOut"
  | "fitMap"
  | "disconnectBranch"
  | "undo"
  | "redo"
  | "copy"
  | "cut"
  | "paste"
  | "find";

export interface ShortcutBinding {
  action: ShortcutAction;
  context: ShortcutContext;
  label: string;
  keys: string;
}

export interface ShortcutConflict {
  action: ShortcutAction;
  conflictingAction: ShortcutAction;
  conflictingLabel: string;
  keys: string;
  message: string;
}

export const DEFAULT_SHORTCUTS: ShortcutBinding[] = [
  { action: "newMap", context: "global", label: "New map", keys: "Ctrl+N" },
  { action: "openMap", context: "global", label: "Open map", keys: "Ctrl+O" },
  { action: "saveMap", context: "global", label: "Save", keys: "Ctrl+S" },
  { action: "closeTab", context: "global", label: "Close map tab", keys: "Ctrl+W" },
  { action: "nextTab", context: "global", label: "Next tab", keys: "Ctrl+Tab" },
  { action: "previousTab", context: "global", label: "Previous tab", keys: "Ctrl+Shift+Tab" },
  { action: "toggleView", context: "global", label: "Switch view", keys: "Ctrl+Shift+O" },
  { action: "zoomIn", context: "global", label: "Zoom in", keys: "Ctrl+Plus" },
  { action: "zoomOut", context: "global", label: "Zoom out", keys: "Ctrl+Minus" },
  { action: "fitMap", context: "global", label: "Fit map", keys: "Ctrl+0" },
  { action: "disconnectBranch", context: "global", label: "Disconnect", keys: "Ctrl+Shift+D" },
  { action: "undo", context: "global", label: "Undo", keys: "Ctrl+Z" },
  { action: "redo", context: "global", label: "Redo", keys: "Ctrl+Y" },
  { action: "copy", context: "global", label: "Copy", keys: "Ctrl+C" },
  { action: "cut", context: "global", label: "Cut", keys: "Ctrl+X" },
  { action: "paste", context: "global", label: "Paste", keys: "Ctrl+V" },
  { action: "find", context: "global", label: "Find", keys: "Ctrl+F" },
];

export const CUSTOMISABLE_SHORTCUT_ACTIONS: ShortcutAction[] = [
  "newMap",
  "closeTab",
  "toggleView",
  "zoomIn",
  "zoomOut",
  "fitMap",
  "disconnectBranch",
];

function contextsOverlap(a: ShortcutContext, b: ShortcutContext): boolean {
  return a === b || a === "global" || b === "global";
}

export function normaliseShortcutKeys(raw: string): string {
  return raw
    .split("+")
    .map((part) => part.trim())
    .filter((part) => part.length > 0)
    .map((part) => {
      const lower = part.toLowerCase();
      switch (lower) {
        case "ctrl":
        case "control":
          return "Ctrl";
        case "shift":
          return "Shift";
        case "alt":
          return "Alt";
        case "meta":
        case "cmd":
        case "win":
          return "Meta";
        case "tab":
          return "Tab";
        case "enter":
        case "return":
          return "Enter";
        case "esc":
        case "escape":
          return "Escape";
        case "plus":
        case "+":
        case "=":
          return "Plus";
        case "minus":
        case "-":
          return "Minus";
        default:
          if (part.length === 1) {
            return part.toUpperCase();
          }
          if (/^f\d+$/i.test(part)) {
            return part.toUpperCase();
          }
          return part.charAt(0).toUpperCase() + part.slice(1);
      }
    })
    .join("+");
}

export function findShortcutConflict(
  bindings: ShortcutBinding[],
  action: ShortcutAction,
  candidateKeys: string,
): ShortcutConflict | null {
  const normalised = normaliseShortcutKeys(candidateKeys);
  if (!normalised) {
    return null;
  }
  const target = bindings.find((b) => b.action === action);
  const targetContext: ShortcutContext = target?.context ?? "global";

  const other = bindings.find(
    (b) =>
      b.action !== action &&
      contextsOverlap(b.context, targetContext) &&
      normaliseShortcutKeys(b.keys).toLowerCase() === normalised.toLowerCase(),
  );

  if (!other) {
    return null;
  }

  return {
    action,
    conflictingAction: other.action,
    conflictingLabel: other.label,
    keys: normalised,
    message: `Shortcut conflict: ${normalised} is already assigned to ${other.label}.`,
  };
}

export function getShortcutKeys(bindings: ShortcutBinding[], action: ShortcutAction): string {
  return bindings.find((b) => b.action === action)?.keys ?? "";
}

export function matchesShortcut(event: KeyboardEvent, combo: string): boolean {
  const normalised = normaliseShortcutKeys(combo);
  if (!normalised) {
    return false;
  }
  const parts = normalised.split("+");
  const needCtrl = parts.includes("Ctrl");
  const needShift = parts.includes("Shift");
  const needAlt = parts.includes("Alt");
  const needMeta = parts.includes("Meta");
  const keyPart = parts.find(
    (part) => part !== "Ctrl" && part !== "Shift" && part !== "Alt" && part !== "Meta",
  );

  if (!keyPart) {
    return false;
  }
  if (
    event.ctrlKey !== needCtrl ||
    event.shiftKey !== needShift ||
    event.altKey !== needAlt ||
    event.metaKey !== needMeta
  ) {
    return false;
  }

  const eventKey = event.key;
  if (keyPart === "Plus") {
    return eventKey === "+" || eventKey === "=";
  }
  if (keyPart === "Minus") {
    return eventKey === "-" || eventKey === "_";
  }
  if (keyPart === "Tab") {
    return eventKey === "Tab";
  }
  return eventKey.toLowerCase() === keyPart.toLowerCase();
}
