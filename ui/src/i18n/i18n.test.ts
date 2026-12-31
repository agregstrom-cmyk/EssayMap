import { describe, expect, it } from "vitest";
import { enGbCatalogue, t } from "./index";

describe("M0-I18N: UK English (en-GB) externalised strings", () => {
  it("M0-I18N-01: loads all required en-GB namespaces with non-empty strings", () => {
    const requiredNamespaces = [
      "ribbon",
      "tabs",
      "inspector",
      "statusBar",
      "dialogs",
      "options",
      "errors",
      "a11y",
    ];

    for (const ns of requiredNamespaces) {
      expect(enGbCatalogue[ns], `namespace '${ns}' must exist`).toBeDefined();
      const entries = Object.entries(enGbCatalogue[ns]);
      expect(entries.length, `namespace '${ns}' must not be empty`).toBeGreaterThan(0);
      for (const [key, value] of entries) {
        expect(typeof value, `${ns}.${key} must be a string`).toBe("string");
        expect(value.trim().length, `${ns}.${key} must not be blank`).toBeGreaterThan(0);
      }
    }
  });

  it("M0-I18N-02: enforces UK English spelling across the entire catalogue", () => {
    const usSpellingPattern =
      /\b(color|colors|colored|organize|organizes|organized|organizing|center|centers|centered|customize|customizes|customized|behavior|behaviors|dialog\s+color)\b/i;

    const violations: string[] = [];
    for (const [ns, entries] of Object.entries(enGbCatalogue)) {
      for (const [key, value] of Object.entries(entries)) {
        if (usSpellingPattern.test(value)) {
          violations.push(`${ns}.${key}: "${value}"`);
        }
      }
    }

    expect(Object.keys(enGbCatalogue).length).toBeGreaterThan(0);
    expect(violations).toEqual([]);
  });

  it("M0-I18N-03: interpolates dynamic tokens and handles singular/plural counts", () => {
    const singleDelete = t("dialogs.deleteBranchConfirm", { count: 1 });
    const multiDelete = t("dialogs.deleteBranchConfirm", { count: 4 });

    expect(singleDelete).toContain("1 descendant");
    expect(singleDelete).not.toContain("1 descendants");
    expect(multiDelete).toContain("4 descendants");

    const outlineAnnouncement = t("a11y.outlineNodePosition", {
      level: 2,
      position: 3,
      total: 5,
    });
    expect(outlineAnnouncement).toContain("2");
    expect(outlineAnnouncement).toContain("3");
    expect(outlineAnnouncement).toContain("5");
  });

  it("M0-I18N-04: falls back safely on missing keys without throwing", () => {
    const result = t("nonexistent.missingKey");
    expect(typeof result).toBe("string");
    expect(result.length).toBeGreaterThan(0);
  });
});
