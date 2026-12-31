import "@testing-library/jest-dom/vitest";
import axe from "axe-core";
import { beforeEach } from "vitest";

if (typeof window !== "undefined" && typeof window.PointerEvent === "undefined") {
  window.PointerEvent = window.MouseEvent as unknown as typeof PointerEvent;
}

if (
  typeof window !== "undefined" &&
  (typeof window.localStorage === "undefined" ||
    typeof window.localStorage.getItem !== "function" ||
    typeof window.localStorage.clear !== "function")
) {
  const store = new Map<string, string>();
  const memoryStorage: Storage = {
    get length() {
      return store.size;
    },
    clear() {
      store.clear();
    },
    getItem(key: string) {
      return store.has(key) ? store.get(key)! : null;
    },
    key(index: number) {
      return Array.from(store.keys())[index] ?? null;
    },
    removeItem(key: string) {
      store.delete(key);
    },
    setItem(key: string, value: string) {
      store.set(key, String(value));
    },
  };
  Object.defineProperty(window, "localStorage", {
    configurable: true,
    writable: true,
    value: memoryStorage,
  });
}

beforeEach(() => {
  window.localStorage?.clear();
});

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
