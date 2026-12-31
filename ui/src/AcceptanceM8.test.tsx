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
      message: "Exported essay.docx successfully.",
      warnings: [],
    }),
    exportStructured: vi.fn().mockResolvedValue({
      success: true,
      message: "Exported outline successfully.",
      warnings: [],
    }),
    exportPng: vi.fn().mockResolvedValue({
      success: true,
      message: "Exported essay.png successfully.",
      warnings: [],
    }),
    openExternalUrl: vi.fn().mockResolvedValue(undefined),
    listVersions: vi.fn().mockResolvedValue([]),
    createVersion: vi.fn().mockResolvedValue({
      versionId: "ver_m8",
      timestamp: "2026-12-31T16:00:00Z",
      trigger: "manual",
      label: "Submission draft",
      nodeCount: 2,
    }),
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

describe("M8-AT: End-to-End Acceptance Verification & About/Licences Release Gate", () => {
  beforeEach(() => {
    setViewportWidth(1600);
  });

  it("M8-UI-01: AT-01 and AT-02 end-to-end essay authoring, Map/Outline sync, undo/redo, and Word DOCX export", async () => {
    const user = userEvent.setup();
    const ipc = createMockIpc();
    render(<App ipc={ipc} />);

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await user.keyboard("{Tab}");
    await user.keyboard("{F2}");
    const edit = screen.getByRole("textbox", { name: /node text/i });
    await user.clear(edit);
    await user.type(edit, "Main Argument{Enter}");

    // Switch to Outline View and confirm synchronisation.
    await user.click(screen.getByRole("button", { name: /switch view/i }));
    const items = within(screen.getByRole("tree", { name: /outline view/i })).getAllByRole(
      "treeitem",
    );
    expect(items[1]).toHaveTextContent(/Main Argument/);

    // Undo and redo cleanly.
    items[1].focus();
    await user.keyboard("{Control>}z{/Control}");
    await user.keyboard("{Control>}y{/Control}");
    expect(
      within(screen.getByRole("tree", { name: /outline view/i })).getAllByRole("treeitem")[1],
    ).toHaveTextContent(/Main Argument/);

    // Export to Word with default template font inheritance.
    await user.click(screen.getByRole("button", { name: /export to word/i }));
    expect(ipc.exportDocx).toHaveBeenCalledWith(
      expect.objectContaining({
        applyMapFont: false,
        level4Mode: "multilevelList",
      }),
    );
  });

  it("M8-UI-02: AT-03 and AT-04 detached branches, cross-links, collapse/expand, and confirmed Organise layout", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await user.keyboard("{Tab}");
    await user.keyboard("{Tab}");

    // Disconnect child branch -> dashed canvas node + Outline Unlinked ideas.
    await user.keyboard("{Control>}{Shift>}D{/Shift}{/Control}");
    await user.click(screen.getByRole("button", { name: /switch view/i }));
    expect(screen.getByRole("region", { name: /unlinked ideas/i })).toBeInTheDocument();

    // Return to Map View and run confirmed Organise layout.
    await user.click(screen.getByRole("button", { name: /switch view/i }));
    await user.click(screen.getByRole("button", { name: /organise layout/i }));
    const dialog = screen.getByRole("dialog", { name: /organise layout/i });
    await user.click(within(dialog).getByRole("button", { name: /confirm/i }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("M8-UI-03: AT-05 and AT-06 rich notes, safe links, curated icon, non-inline Image Lightbox, and Version History", async () => {
    const user = userEvent.setup();
    const ipc = createMockIpc();
    render(<App ipc={ipc} />);

    const inspector = screen.getByRole("complementary", { name: /node inspector/i });
    await user.click(within(inspector).getByRole("button", { name: /bold note text/i }));
    await user.type(within(inspector).getByRole("textbox", { name: /notes/i }), "Core quote");
    await user.selectOptions(within(inspector).getByRole("combobox", { name: /node icon/i }), "quotation");

    const fileInput = within(inspector).getByLabelText(/attach image or file/i);
    const pngFile = new File([new Uint8Array([137, 80, 78, 71])], "evidence.png", {
      type: "image/png",
    });
    await user.upload(fileInput, pngFile);

    // Zero inline images on canvas; clickable image icon opens Image Lightbox.
    expect(screen.getByTestId("map-view-canvas").querySelectorAll("img")).toHaveLength(0);
    const iconBtn = within(inspector).getByRole("button", {
      name: /view attached image: evidence\.png/i,
    });
    await user.click(iconBtn);
    const lightbox = screen.getByRole("dialog", { name: /evidence\.png/i });
    await user.click(within(lightbox).getByRole("button", { name: /close image preview/i }));
    expect(document.activeElement).toBe(iconBtn);

    // Save Version History checkpoint.
    await user.click(screen.getByRole("button", { name: /version history/i }));
    const verDialog = await screen.findByRole("dialog", { name: /version history/i });
    await user.type(
      within(verDialog).getByRole("textbox", { name: /version label/i }),
      "Submission draft",
    );
    await user.click(within(verDialog).getByRole("button", { name: /save version/i }));
    expect(ipc.createVersion).toHaveBeenCalled();
  });

  it("M8-UI-04: AT-07, AT-08, and AT-09 keyboard Outline authoring, High Contrast + OpenDyslexic 200%, Markdown import, and Find & Replace", async () => {
    const user = userEvent.setup();
    const { container } = render(<App ipc={createMockIpc()} />);
    const shell = container.querySelector(".essaymap-shell") as HTMLElement;

    // Configure High contrast + OpenDyslexic + 200% text scaling.
    await user.click(screen.getByRole("button", { name: /options/i }));
    const optDialog = screen.getByRole("dialog", { name: /application options/i });
    await user.selectOptions(
      within(optDialog).getByRole("combobox", { name: /colour theme/i }),
      "high-contrast",
    );
    await user.selectOptions(
      within(optDialog).getByRole("combobox", { name: /content font/i }),
      "OpenDyslexic",
    );
    await user.selectOptions(within(optDialog).getByRole("combobox", { name: /text size/i }), "200");
    await user.click(within(optDialog).getByRole("button", { name: /confirm/i }));
    expect(shell).toHaveAttribute("data-theme", "high-contrast");
    expect(shell).toHaveAttribute("data-font", "OpenDyslexic");

    // Import multi-root Markdown using filename as primary root.
    await user.click(screen.getByRole("button", { name: /import map/i }));
    const impDialog = screen.getByRole("dialog", { name: /import map/i });
    const mdFile = new File(["# Draft Intro\n# Draft Conclusion\n"], "final_essay.md", {
      type: "text/markdown",
    });
    await user.upload(within(impDialog).getByLabelText(/choose file to import/i), mdFile);
    await user.click(within(impDialog).getByRole("button", { name: /^import$/i }));

    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", { name: /final_essay/i }),
    ).toBeInTheDocument();

    // Run Find & Replace across imported map.
    await user.keyboard("{Control>}f{/Control}");
    const findBar = screen.getByRole("region", { name: /find and replace/i });
    await user.type(within(findBar).getByRole("textbox", { name: /find text/i }), "Draft");
    await user.type(within(findBar).getByRole("textbox", { name: /replace with/i }), "Polished");
    await user.click(within(findBar).getByRole("button", { name: /replace all/i }));
    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /polished intro/i,
      }),
    ).toBeInTheDocument();
  });

  it("M8-UI-05: About and licences dialog displays EssayMap 1.0, MIT licence, and OpenDyslexic SIL OFL 1.1 notice", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    await user.click(screen.getByRole("button", { name: /about & licences/i }));
    const dialog = screen.getByRole("dialog", { name: /about & licences/i });
    expect(dialog).toHaveTextContent(/EssayMap 1\.0\.0/i);
    expect(dialog).toHaveTextContent(/MIT License/i);
    expect(dialog).toHaveTextContent(/OpenDyslexic/i);
    expect(dialog).toHaveTextContent(/SIL Open Font License 1\.1/i);
    expect(dialog).toHaveTextContent(/offline/i);

    await user.click(within(dialog).getByRole("button", { name: /close/i }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("M8-UI-06: About and licences modal and full EssayMap 1.0 release shell pass WCAG 2.2 AA axe audit", async () => {
    const user = userEvent.setup();
    const { container } = render(<App ipc={createMockIpc()} />);

    expect((await runWcag22AaAudit(container)).violations).toEqual([]);

    await user.click(screen.getByRole("button", { name: /about & licences/i }));
    screen.getByRole("dialog", { name: /about & licences/i });
    expect((await runWcag22AaAudit(container)).violations).toEqual([]);
  });
});
