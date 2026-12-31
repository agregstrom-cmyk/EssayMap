import "@testing-library/jest-dom/vitest";
import axe from "axe-core";

if (typeof window !== "undefined" && typeof window.PointerEvent === "undefined") {
  window.PointerEvent = window.MouseEvent as unknown as typeof PointerEvent;
}

export async function runWcag22AaAudit(container: HTMLElement): Promise<axe.AxeResults> {
  return axe.run(container, {
    runOnly: {
      type: "tag",
      values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"],
    },
    rules: {
      // jsdom does not compute visual CSS colours; real contrast is verified in E2E/browser tests.
      "color-contrast": { enabled: false },
    },
  });
}
