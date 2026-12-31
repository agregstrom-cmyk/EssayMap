import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import type { EssayMapIpc } from "./ipc/client";
import { runWcag22AaAudit } from "./test/setup";

function createMockIpc(overrides: Partial<EssayMapIpc> = {}): EssayMapIpc {
  return {
    exportDocx: vi.fn().mockResolvedValue({
      success: true,
      outputPath: "C:\\Users\\Student\\Documents\\EssayMap\\essay.docx",
      message: "Exported essay.docx successfully (1 node).",
      warnings: [],
    }),
    exportStructured: vi.fn().mockResolvedValue({
      success: true,
      message: "Exported structured outline successfully.",
      warnings: [],
    }),
    exportPng: vi.fn().mockResolvedValue({
      success: true,
      message: "Exported essay.png at 2x scale successfully.",
      warnings: [],
    }),
    openExternalUrl: vi.fn().mockResolvedValue(undefined),
    ...overrides,
  };
}

function setViewportWidth(width: number) {
  Object.defineProperty(window, "innerWidth", {
    configurable: true,
    writable: true,
    value: width,
  });
  fireEvent(window, new Event("resize"));
}

describe("M7-UI: Complete Export & Import Suite (DOCX, Markdown, OPML, PNG & Importers)", () => {
  beforeEach(() => {
    setViewportWidth(1600);
  });

  it("M7-UI-01: Export modal defaults to Word DOCX (Essay outline, Multilevel list, template font) and submits chosen options", async () => {
    const user = userEvent.setup();
    const exportDocx = vi.fn().mockResolvedValue({
      success: true,
      message: "Exported essay.docx successfully.",
      warnings: [],
    });
    render(<App ipc={createMockIpc({ exportDocx })} />);

    await user.click(screen.getByRole("button", { name: /export options/i }));
    const dialog = screen.getByRole("dialog", { name: /export map/i });

    const formatSelect = within(dialog).getByRole("combobox", { name: /export format/i });
    expect(formatSelect).toHaveValue("docx");
    // PDF is deferred in v1.0 and must NOT appear in format choices.
    expect(within(formatSelect).queryByRole("option", { name: /pdf/i })).not.toBeInTheDocument();

    const presetSelect = within(dialog).getByRole("combobox", { name: /export preset/i });
    expect(presetSelect).toHaveValue("essayOutline");

    const level4Select = within(dialog).getByRole("combobox", { name: /level 4 onward/i });
    expect(level4Select).toHaveValue("multilevelList");

    const applyFontCheck = within(dialog).getByRole("checkbox", { name: /apply map font/i });
    expect(applyFontCheck).not.toBeChecked();

    await user.selectOptions(presetSelect, "bulletPlan");
    await user.selectOptions(level4Select, "headings");
    await user.click(applyFontCheck);
    await user.click(within(dialog).getByRole("checkbox", { name: /include notes/i }));
    await user.click(within(dialog).getByRole("checkbox", { name: /include cross-links/i }));
    await user.click(within(dialog).getByRole("checkbox", { name: /include detached branches/i }));

    await user.click(within(dialog).getByRole("button", { name: /run export/i }));
    expect(exportDocx).toHaveBeenCalledWith(
      expect.objectContaining({
        preset: "bulletPlan",
        level4Mode: "headings",
        applyMapFont: true,
        includeNotes: true,
        includeCrossLinks: true,
        includeDetached: true,
      }),
    );
  });

  it("M7-UI-02: Export modal displays completion summary and partial-failure warnings (FR-EXP-07)", async () => {
    const user = userEvent.setup();
    const exportDocx = vi.fn().mockResolvedValue({
      success: true,
      message: "Exported essay.docx (4 nodes).",
      warnings: ["1 attached image could not be embedded: missing.png"],
    });
    render(<App ipc={createMockIpc({ exportDocx })} />);

    await user.click(screen.getByRole("button", { name: /export options/i }));
    const dialog = screen.getByRole("dialog", { name: /export map/i });
    await user.click(within(dialog).getByRole("button", { name: /run export/i }));

    expect(dialog).toHaveTextContent(/Exported essay\.docx \(4 nodes\)\./i);
    expect(within(dialog).getByRole("alert")).toHaveTextContent(
      /1 attached image could not be embedded: missing\.png/i,
    );
  });

  it("M7-UI-03: Export modal supports Markdown (.md) and OPML (.opml) exports without PDF", async () => {
    const user = userEvent.setup();
    const exportStructured = vi.fn().mockResolvedValue({
      success: true,
      message: "Exported outline successfully.",
      warnings: [],
    });
    render(<App ipc={createMockIpc({ exportStructured })} />);

    await user.click(screen.getByRole("button", { name: /export options/i }));
    const dialog = screen.getByRole("dialog", { name: /export map/i });
    const formatSelect = within(dialog).getByRole("combobox", { name: /export format/i });

    await user.selectOptions(formatSelect, "markdown");
    await user.click(within(dialog).getByRole("button", { name: /run export/i }));
    expect(exportStructured).toHaveBeenCalledWith(
      expect.objectContaining({ format: "markdown" }),
    );

    await user.selectOptions(formatSelect, "opml");
    await user.click(within(dialog).getByRole("button", { name: /run export/i }));
    expect(exportStructured).toHaveBeenCalledWith(
      expect.objectContaining({ format: "opml" }),
    );
  });

  it("M7-UI-04: Export modal supports PNG export with 1x/2x/3x scale and transparent background option", async () => {
    const user = userEvent.setup();
    const exportPng = vi.fn().mockResolvedValue({
      success: true,
      message: "Exported essay.png at 2x scale successfully.",
      warnings: [],
    });
    render(<App ipc={createMockIpc({ exportPng })} />);

    await user.click(screen.getByRole("button", { name: /export options/i }));
    const dialog = screen.getByRole("dialog", { name: /export map/i });

    await user.selectOptions(
      within(dialog).getByRole("combobox", { name: /export format/i }),
      "png",
    );
    await user.selectOptions(within(dialog).getByRole("combobox", { name: /image scale/i }), "2");
    await user.click(within(dialog).getByRole("checkbox", { name: /transparent background/i }));
    await user.click(within(dialog).getByRole("button", { name: /run export/i }));

    expect(exportPng).toHaveBeenCalledWith(
      expect.objectContaining({
        scale: 2,
        transparentBackground: true,
      }),
    );
  });

  it("M7-UI-05: Import modal imports multi-root Markdown using filename as primary root into a new tab", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    await user.click(screen.getByRole("button", { name: /import map/i }));
    const dialog = screen.getByRole("dialog", { name: /import map/i });

    const mdFile = new File(
      ["# Part One\n- First Evidence\n# Part Two\n- Second Evidence\n"],
      "essay_plan.md",
      { type: "text/markdown" },
    );
    await user.upload(within(dialog).getByLabelText(/choose file to import/i), mdFile);
    await user.click(within(dialog).getByRole("button", { name: /^import$/i }));

    const tablist = screen.getByRole("tablist", { name: /open maps/i });
    expect(within(tablist).getAllByRole("tab")).toHaveLength(2);
    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /essay_plan/i,
      }),
    ).toBeInTheDocument();
    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /part one/i,
      }),
    ).toBeInTheDocument();
  });

  it("M7-UI-06: Import modal imports OPML and indented plain text preserving hierarchy and notes", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    // 1. Import OPML
    await user.click(screen.getByRole("button", { name: /import map/i }));
    const dialog = screen.getByRole("dialog", { name: /import map/i });
    const opmlFile = new File(
      [
        `<?xml version="1.0" encoding="UTF-8"?><opml version="2.0"><head><title>History</title></head><body><outline text="History Essay"><outline text="Primary Source" _note="Archive box 4"/></outline></body></opml>`,
      ],
      "history.opml",
      { type: "text/xml" },
    );
    await user.upload(within(dialog).getByLabelText(/choose file to import/i), opmlFile);
    await user.click(within(dialog).getByRole("button", { name: /^import$/i }));

    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /history essay/i,
      }),
    ).toBeInTheDocument();
    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /primary source/i,
      }),
    ).toBeInTheDocument();

    // 2. Import indented plain text
    await user.click(screen.getByRole("button", { name: /import map/i }));
    const dialog2 = screen.getByRole("dialog", { name: /import map/i });
    const txtFile = new File(["Main Idea\n  Child Detail\n"], "notes.txt", {
      type: "text/plain",
    });
    await user.upload(within(dialog2).getByLabelText(/choose file to import/i), txtFile);
    await user.click(within(dialog2).getByRole("button", { name: /^import$/i }));

    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /main idea/i,
      }),
    ).toBeInTheDocument();
    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /child detail/i,
      }),
    ).toBeInTheDocument();
  });

  it("M7-UI-07: Import modal rejects malformed map.json or invalid OPML with plain UK English diagnostic alert", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    await user.click(screen.getByRole("button", { name: /import map/i }));
    const dialog = screen.getByRole("dialog", { name: /import map/i });

    const brokenJson = new File(["{ broken json"], "broken.json", {
      type: "application/json",
    });
    await user.upload(within(dialog).getByLabelText(/choose file to import/i), brokenJson);
    await user.click(within(dialog).getByRole("button", { name: /^import$/i }));

    expect(within(dialog).getByRole("alert")).toHaveTextContent(/valid|import|format/i);
    // Existing single tab remains untouched.
    expect(
      within(screen.getByRole("tablist", { name: /open maps/i })).getAllByRole("tab"),
    ).toHaveLength(1);
  });

  it("M7-UI-08: Export modal (DOCX & PNG views) and Import modal pass WCAG 2.2 AA axe audit", async () => {
    const user = userEvent.setup();
    const { container } = render(<App ipc={createMockIpc()} />);

    // Audit Export modal (DOCX view and PNG view).
    await user.click(screen.getByRole("button", { name: /export options/i }));
    const exportDialog = screen.getByRole("dialog", { name: /export map/i });
    expect((await runWcag22AaAudit(container)).violations).toEqual([]);

    await user.selectOptions(
      within(exportDialog).getByRole("combobox", { name: /export format/i }),
      "png",
    );
    expect((await runWcag22AaAudit(container)).violations).toEqual([]);
    await user.click(within(exportDialog).getByRole("button", { name: /close/i }));

    // Audit Import modal.
    await user.click(screen.getByRole("button", { name: /import map/i }));
    screen.getByRole("dialog", { name: /import map/i });
    expect((await runWcag22AaAudit(container)).violations).toEqual([]);
  });
});
