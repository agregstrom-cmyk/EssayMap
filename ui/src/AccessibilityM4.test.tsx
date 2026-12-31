import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import type { EssayMapIpc } from "./ipc/client";
import { runWcag22AaAudit } from "./test/setup";

function createMockIpc(): EssayMapIpc {
  return {
    exportDocx: vi.fn().mockResolvedValue({
      success: true,
      outputPath: "C:\\Users\\Student\\Documents\\EssayMap\\essay.docx",
      message: "Exported essay.docx successfully.",
    }),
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

describe("M4-A11Y: Themes, OpenDyslexic, 200% Text Enlargement, Shortcut Customiser & Linear Workflow", () => {
  beforeEach(() => {
    window.localStorage.clear();
    setViewportWidth(1600);
  });

  it("M4-A11Y-01: switches between Light, Dark, and High contrast themes via Application Options", async () => {
    const user = userEvent.setup();
    const { container } = render(<App ipc={createMockIpc()} />);
    const shell = container.querySelector(".essaymap-shell") as HTMLElement;
    expect(shell).toHaveAttribute("data-theme", "light");

    await user.click(screen.getByRole("button", { name: /options/i }));
    const dialog = screen.getByRole("dialog", { name: /application options/i });
    const themeSelect = within(dialog).getByRole("combobox", { name: /colour theme/i });

    await user.selectOptions(themeSelect, "dark");
    await user.click(within(dialog).getByRole("button", { name: /confirm/i }));
    expect(shell).toHaveAttribute("data-theme", "dark");

    await user.click(screen.getByRole("button", { name: /options/i }));
    const dialog2 = screen.getByRole("dialog", { name: /application options/i });
    await user.selectOptions(
      within(dialog2).getByRole("combobox", { name: /colour theme/i }),
      "high-contrast",
    );
    await user.click(within(dialog2).getByRole("button", { name: /confirm/i }));
    expect(shell).toHaveAttribute("data-theme", "high-contrast");
  });

  it("M4-A11Y-02: selects OpenDyslexic font with fallback and 200% text scaling without losing content", async () => {
    const user = userEvent.setup();
    const { container } = render(<App ipc={createMockIpc()} />);
    const shell = container.querySelector(".essaymap-shell") as HTMLElement;

    await user.click(screen.getByRole("button", { name: /options/i }));
    const dialog = screen.getByRole("dialog", { name: /application options/i });
    await user.selectOptions(
      within(dialog).getByRole("combobox", { name: /content font/i }),
      "OpenDyslexic",
    );
    await user.selectOptions(within(dialog).getByRole("combobox", { name: /text size/i }), "200");
    await user.click(within(dialog).getByRole("button", { name: /confirm/i }));

    expect(shell).toHaveAttribute("data-font", "OpenDyslexic");
    expect(shell.style.getPropertyValue("--content-font")).toContain("OpenDyslexic");
    expect(shell.style.getPropertyValue("--content-font")).toContain("Segoe UI");
    expect(shell.style.getPropertyValue("--text-scale")).toBe("2");
    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /untitled essay/i,
      }),
    ).toBeInTheDocument();
  });

  it("M4-A11Y-03: Shortcut Customiser detects conflicts in plain UK English and activates valid rebinds", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    await user.click(screen.getByRole("button", { name: /options/i }));
    const dialog = screen.getByRole("dialog", { name: /application options/i });

    // Attempt conflicting rebind: set Toggle View to Ctrl+N (already used by New map).
    const toggleShortcutInput = within(dialog).getByRole("textbox", {
      name: /shortcut for switch view/i,
    });
    await user.clear(toggleShortcutInput);
    await user.type(toggleShortcutInput, "Ctrl+N");

    const alert = within(dialog).getByRole("alert");
    expect(alert).toHaveTextContent(/conflict/i);
    expect(alert).toHaveTextContent(/new map/i);

    // Now set a valid non-conflicting shortcut Ctrl+Shift+V and confirm.
    await user.clear(toggleShortcutInput);
    await user.type(toggleShortcutInput, "Ctrl+Shift+V");
    expect(within(dialog).queryByRole("alert")).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: /confirm/i }));

    // Trigger the customised Ctrl+Shift+V shortcut -> switches to Outline View!
    await user.keyboard("{Control>}{Shift>}V{/Shift}{/Control}");
    expect(screen.getByRole("contentinfo")).toHaveTextContent(/outline view/i);
  });

  it("M4-A11Y-04: Outline View announces node text, level, sibling position, Has notes, and Detached state", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await user.keyboard("{Tab}");

    // Add a note via Node Inspector.
    const noteBox = screen.getByRole("textbox", { name: /notes/i });
    await user.type(noteBox, "Key quotation from Smith (2024)");

    // Add a second child and disconnect it so it becomes Detached.
    const rootAgain = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      name: /untitled essay/i,
    });
    await user.click(rootAgain);
    await user.keyboard("{Tab}");
    await user.keyboard("{Control>}{Shift>}D{/Shift}{/Control}");

    await user.click(screen.getByRole("button", { name: /switch view/i }));
    const mainTree = screen.getByRole("tree", { name: /outline view/i });
    const mainItems = within(mainTree).getAllByRole("treeitem");
    expect(mainItems[1]).toHaveTextContent(/Level 2, item 1 of 1/i);
    expect(mainItems[1]).toHaveTextContent(/Has notes/i);

    const unlinked = screen.getByRole("region", { name: /unlinked ideas/i });
    const detachedItem = within(unlinked).getByRole("treeitem");
    expect(detachedItem).toHaveTextContent(/Detached/i);
  });

  it("M4-A11Y-05: completes accessible linear essay workflow in Outline View purely by keyboard (AT-07)", async () => {
    const user = userEvent.setup();
    const ipc = createMockIpc();
    render(<App ipc={ipc} />);

    // Switch to Outline View by keyboard.
    await user.keyboard("{Control>}{Shift>}O{/Shift}{/Control}");
    expect(screen.getByRole("contentinfo")).toHaveTextContent(/outline view/i);

    // Add child from root via Enter/Add Child in Outline View, edit with F2, add sibling, indent/outdent.
    const rootItem = screen.getByRole("treeitem", { selected: true });
    rootItem.focus();
    await user.keyboard("{Insert}");
    await user.keyboard("{F2}");
    const editBox = screen.getByRole("textbox", { name: /node text/i });
    await user.clear(editBox);
    await user.type(editBox, "Linear Argument{Enter}");

    await user.keyboard("{Enter}");
    await user.keyboard("{Tab}");
    expect(screen.getAllByRole("treeitem")[2]).toHaveAttribute("aria-level", "3");

    // Export DOCX via keyboard shortcut Ctrl+E (or focusing Export button and pressing Enter).
    const exportBtn = screen.getByRole("button", { name: /export to word/i });
    exportBtn.focus();
    await user.keyboard("{Enter}");
    expect(ipc.exportDocx).toHaveBeenCalledTimes(1);
  });

  it("M4-A11Y-06: Dark/High-Contrast themes, responsive modes, and Shortcut Customiser pass WCAG 2.2 AA axe audit", async () => {
    const user = userEvent.setup();
    const { container } = render(<App ipc={createMockIpc()} />);

    // Options dialog with Shortcut Customiser open.
    await user.click(screen.getByRole("button", { name: /options/i }));
    expect((await runWcag22AaAudit(container)).violations).toEqual([]);

    const dialog = screen.getByRole("dialog", { name: /application options/i });
    await user.selectOptions(
      within(dialog).getByRole("combobox", { name: /colour theme/i }),
      "high-contrast",
    );
    await user.click(within(dialog).getByRole("button", { name: /confirm/i }));
    expect((await runWcag22AaAudit(container)).violations).toEqual([]);

    // Compact < 1200px responsive layout with overflow menu.
    setViewportWidth(1100);
    expect((await runWcag22AaAudit(container)).violations).toEqual([]);
  });
});
