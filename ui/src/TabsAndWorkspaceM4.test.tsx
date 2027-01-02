import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import type { EssayMapIpc } from "./ipc/client";
import { openRibbonTab } from "./test/ribbonHelper";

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

describe("M4-TAB: Vertical Map Tabs, Per-Map State Preservation & Responsive Workspace", () => {
  beforeEach(() => {
    window.localStorage.clear();
    setViewportWidth(1600);
  });

  it("M4-TAB-01: creates, switches, and closes vertical map tabs via UI and Ctrl+N/Ctrl+Tab/Ctrl+W", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const tablist = screen.getByRole("tablist", { name: /open maps/i });
    expect(tablist).toHaveAttribute("aria-orientation", "vertical");
    expect(within(tablist).getAllByRole("tab")).toHaveLength(1);

    // Create a second map via Ctrl+N.
    await user.keyboard("{Control>}n{/Control}");
    const tabs = within(tablist).getAllByRole("tab");
    expect(tabs).toHaveLength(2);
    expect(tabs[1]).toHaveAttribute("aria-selected", "true");

    // Cycle back to Tab 1 via Ctrl+Tab.
    await user.keyboard("{Control>}{Tab}{/Control}");
    expect(within(tablist).getAllByRole("tab")[0]).toHaveAttribute("aria-selected", "true");

    // Close Tab 1 via Ctrl+W (clean tab closes immediately, leaving 1 tab).
    await user.keyboard("{Control>}w{/Control}");
    expect(within(tablist).getAllByRole("tab")).toHaveLength(1);
    expect(within(tablist).getAllByRole("tab")[0]).toHaveAttribute("aria-selected", "true");
  });

  it("M4-TAB-02: switching vertical tabs preserves each map's selection, zoom, and view mode", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    // Map 1: add a child, zoom to 120%, switch to Outline View.
    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await user.keyboard("{Tab}");
    await openRibbonTab(user, "View");
    await user.click(screen.getByRole("button", { name: /zoom in/i }));
    await user.click(screen.getByRole("button", { name: /zoom in/i }));
    await user.click(screen.getByRole("button", { name: /switch view/i }));

    expect(screen.getByRole("contentinfo")).toHaveTextContent(/zoom 120%/i);
    expect(screen.getByRole("contentinfo")).toHaveTextContent(/outline view/i);
    expect(screen.getByRole("contentinfo")).toHaveTextContent(/2 nodes/i);

    // Open Map 2 -> starts clean at 100%, Map View, 1 node.
    await user.keyboard("{Control>}n{/Control}");
    expect(screen.getByRole("contentinfo")).toHaveTextContent(/zoom 100%/i);
    expect(screen.getByRole("contentinfo")).toHaveTextContent(/map view/i);
    expect(screen.getByRole("contentinfo")).toHaveTextContent(/1 nodes/i);

    // Switch back to Map 1 -> restores 120%, Outline View, 2 nodes!
    const tabs = within(screen.getByRole("tablist", { name: /open maps/i })).getAllByRole("tab");
    await user.click(tabs[0]);
    expect(screen.getByRole("contentinfo")).toHaveTextContent(/zoom 120%/i);
    expect(screen.getByRole("contentinfo")).toHaveTextContent(/outline view/i);
    expect(screen.getByRole("contentinfo")).toHaveTextContent(/2 nodes/i);
  });

  it("M4-TAB-03: displays unsaved indicator on edited tab and prompts before closing dirty tab", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    // Open a second tab, then make an edit in Tab 2 so it has unsaved changes.
    await user.keyboard("{Control>}n{/Control}");
    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await user.keyboard("{Tab}");

    const tablist = screen.getByRole("tablist", { name: /open maps/i });
    const dirtyTab = within(tablist).getAllByRole("tab")[1];
    expect(dirtyTab).toHaveAttribute("data-unsaved", "true");

    // Attempt to close dirty tab -> prompts before closing.
    await user.keyboard("{Control>}w{/Control}");
    const closeDialog = screen.getByRole("dialog", { name: /unsaved changes/i });

    // Cancel keeps the tab open.
    await user.click(within(closeDialog).getByRole("button", { name: /cancel/i }));
    expect(within(tablist).getAllByRole("tab")).toHaveLength(2);

    // Close again and Confirm closes the tab.
    await user.keyboard("{Control>}w{/Control}");
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: /confirm/i }));
    expect(within(tablist).getAllByRole("tab")).toHaveLength(1);
  });

  it("M4-TAB-04: responsive breakpoints switch inspector to overlay under 1500px and collapse tabs to icons under 1200px", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    // >= 1500px: docked inspector, expanded tab labels.
    expect(screen.getByRole("complementary", { name: /node inspector/i })).toHaveAttribute(
      "data-inspector-mode",
      "docked",
    );
    expect(screen.getByRole("navigation", { name: /open maps/i })).toHaveAttribute(
      "data-compact",
      "false",
    );

    // < 1500px: inspector switches to collapsible overlay.
    setViewportWidth(1366);
    expect(screen.getByRole("complementary", { name: /node inspector/i })).toHaveAttribute(
      "data-inspector-mode",
      "overlay",
    );

    // < 1200px: tab strip collapses to icons while keeping accessible tab labels, and overflow menu appears.
    setViewportWidth(1100);
    expect(screen.getByRole("navigation", { name: /open maps/i })).toHaveAttribute(
      "data-compact",
      "true",
    );
    const tab = within(screen.getByRole("tablist", { name: /open maps/i })).getByRole("tab");
    expect(tab).toHaveAccessibleName(/untitled essay/i);

    const overflowBtn = screen.getByRole("button", { name: /more commands/i });
    await user.click(overflowBtn);
    expect(overflowBtn).toHaveAttribute("aria-expanded", "true");
  });

  it("M4-TAB-05: Node Inspector panel is collapsible and persists visibility across sessions", async () => {
    const user = userEvent.setup();
    const { unmount } = render(<App ipc={createMockIpc()} />);

    await openRibbonTab(user, "View");
    const toggleBtn = screen.getByRole("button", { name: /toggle node inspector/i });
    expect(toggleBtn).toHaveAttribute("aria-expanded", "true");

    await user.click(toggleBtn);
    expect(toggleBtn).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByRole("complementary", { name: /node inspector/i })).not.toBeInTheDocument();

    unmount();
    render(<App ipc={createMockIpc()} />);
    await openRibbonTab(user, "View");
    expect(screen.getByRole("button", { name: /toggle node inspector/i })).toHaveAttribute(
      "aria-expanded",
      "false",
    );
    expect(screen.queryByRole("complementary", { name: /node inspector/i })).not.toBeInTheDocument();
  });

  it("M4-TAB-06: Ribbon groups commands under File, Home, Insert, View, and Export with text labels and tooltips", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const ribbonTabs = screen.getByRole("tablist", { name: /ribbon sections/i });
    for (const label of ["File", "Home", "Insert", "View", "Export"]) {
      const tab = within(ribbonTabs).getByRole("tab", { name: label });
      await user.click(tab);
      expect(tab).toHaveAttribute("aria-selected", "true");
    }

    await openRibbonTab(user, "File");
    const newMapBtn = screen.getByRole("button", { name: /new map/i });
    expect(newMapBtn).toHaveAttribute("title");
  });
});
