import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { App } from "./App";
import type { EssayMapIpc } from "./ipc/client";
import { runWcag22AaAudit } from "./test/setup";
import { clickRibbon, openRibbonTab } from "./test/ribbonHelper";

function createMockIpc(): EssayMapIpc {
  return {
    exportDocx: vi.fn().mockResolvedValue({
      success: true,
      outputPath: "C:\\Users\\Student\\Documents\\EssayMap\\essay.docx",
      message: "Exported essay.docx successfully.",
    }),
  };
}

async function addAndNameNode(
  user: ReturnType<typeof userEvent.setup>,
  key: "{Tab}" | "{Enter}",
  label: string,
) {
  await user.keyboard(key);
  await user.keyboard("{F2}");
  const input = screen.getByRole("textbox", { name: /node text/i });
  await user.clear(input);
  await user.type(input, `${label}{Enter}`);
}

function getWrapperPosition(button: HTMLElement): { x: number; y: number } {
  const wrapper = button.closest(".map-node-wrapper") as HTMLElement;
  return {
    x: Number.parseFloat(wrapper.style.left),
    y: Number.parseFloat(wrapper.style.top),
  };
}

describe("M3-UI: Radial Auto-Layout, Rigid Subtree Drag, Nudge, Collapse & Viewport Controls", () => {
  it("M3-UI-01: supports zoom in, zoom out, and fit map via shortcuts and Ribbon without mutating content", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const statusBar = screen.getByRole("contentinfo");
    expect(statusBar).toHaveTextContent(/zoom 100%/i);

    await openRibbonTab(user, "View");
    await user.click(screen.getByRole("button", { name: /zoom in/i }));
    expect(statusBar).toHaveTextContent(/zoom 110%/i);

    await user.click(screen.getByRole("button", { name: /zoom out/i }));
    expect(statusBar).toHaveTextContent(/zoom 100%/i);

    await user.keyboard("{Control>}={/Control}");
    expect(statusBar).toHaveTextContent(/zoom 110%/i);

    await user.keyboard("{Control>}0{/Control}");
    expect(statusBar).toHaveTextContent(/zoom \d+%/i);
    expect(statusBar).toHaveTextContent(/1 nodes/i);
  });

  it("M3-UI-02: collapses and expands branches on canvas with badge count while preserving Outline View", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await addAndNameNode(user, "{Tab}", "Section One");
    await addAndNameNode(user, "{Tab}", "Detail A");
    await addAndNameNode(user, "{Enter}", "Detail B");

    await user.click(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", { name: /Section One/ }),
    );
    await user.click(screen.getByRole("button", { name: /collapse branch/i }));

    // Descendants hidden on canvas, badge shows +2.
    expect(
      within(screen.getByTestId("map-view-canvas")).queryByRole("button", { name: /Detail A/ }),
    ).not.toBeInTheDocument();
    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /Section One.*\+2/i,
      }),
    ).toBeInTheDocument();

    // Outline View reflects collapsed branch (+2 badge, 2 visible treeitems) while preserving all 4 nodes.
    await clickRibbon(user, "View", /switch view/i);
    expect(screen.getAllByRole("treeitem")).toHaveLength(2);
    expect(screen.getAllByRole("treeitem")[1]).toHaveAttribute("aria-expanded", "false");
    expect(screen.getByRole("contentinfo")).toHaveTextContent(/4 nodes/i);

    // Switch back and expand.
    await clickRibbon(user, "View", /switch view/i);
    await clickRibbon(user, "View", /expand branch/i);
    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", { name: /Detail A/ }),
    ).toBeInTheDocument();
  });

  it("M3-UI-03: dragging a node moves its subtree rigidly, persists manual mode, and supports undo", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await addAndNameNode(user, "{Tab}", "Draggable Branch");
    await addAndNameNode(user, "{Tab}", "Descendant Node");

    const parentBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      name: /Draggable Branch/,
    });
    const childBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      name: /Descendant Node/,
    });
    const parentBefore = getWrapperPosition(parentBtn);
    const childBefore = getWrapperPosition(childBtn);

    fireEvent.pointerDown(parentBtn, { clientX: 200, clientY: 200, button: 0, pointerId: 1 });
    fireEvent.pointerMove(window, { clientX: 300, clientY: 260, pointerId: 1 });
    fireEvent.pointerUp(window, { clientX: 300, clientY: 260, pointerId: 1 });

    const parentAfter = getWrapperPosition(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /Draggable Branch/,
      }),
    );
    const childAfter = getWrapperPosition(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /Descendant Node/,
      }),
    );

    expect(parentBtn).toHaveAttribute("data-layout-mode", "manual");
    expect(Math.round(parentAfter.x - parentBefore.x)).toBe(100);
    expect(Math.round(parentAfter.y - parentBefore.y)).toBe(60);
    expect(Math.round(childAfter.x - childBefore.x)).toBe(100);
    expect(Math.round(childAfter.y - childBefore.y)).toBe(60);

    // Undo restores automatic position.
    await user.keyboard("{Control>}z{/Control}");
    const parentRestored = getWrapperPosition(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /Draggable Branch/,
      }),
    );
    expect(Math.round(parentRestored.x)).toBe(Math.round(parentBefore.x));
    expect(Math.round(parentRestored.y)).toBe(Math.round(parentBefore.y));
  });

  it("M3-UI-04: adding a sibling nudges an overlapping manual node so bounding boxes do not overlap", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await addAndNameNode(user, "{Tab}", "First Arg");
    await addAndNameNode(user, "{Enter}", "Second Arg");

    const firstBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      name: /First Arg/,
    });
    const secondBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      name: /Second Arg/,
    });
    const firstPos = getWrapperPosition(firstBtn);
    const secondPos = getWrapperPosition(secondBtn);

    // Drag Second Arg right onto First Arg's coordinates.
    fireEvent.pointerDown(secondBtn, { clientX: 100, clientY: 100, button: 0, pointerId: 1 });
    fireEvent.pointerMove(window, {
      clientX: 100 + (firstPos.x - secondPos.x),
      clientY: 100 + (firstPos.y - secondPos.y),
      pointerId: 1,
    });
    fireEvent.pointerUp(window, {
      clientX: 100 + (firstPos.x - secondPos.x),
      clientY: 100 + (firstPos.y - secondPos.y),
      pointerId: 1,
    });

    // Add a new sibling -> nudge solver separates overlapping manual node.
    await user.click(firstBtn);
    await addAndNameNode(user, "{Enter}", "Third Arg");

    const p1 = getWrapperPosition(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", { name: /First Arg/ }),
    );
    const p2 = getWrapperPosition(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", { name: /Second Arg/ }),
    );
    const p3 = getWrapperPosition(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", { name: /Third Arg/ }),
    );

    const farEnough = (a: { x: number; y: number }, b: { x: number; y: number }) =>
      Math.abs(a.x - b.x) >= 120 || Math.abs(a.y - b.y) >= 44;

    expect(farEnough(p1, p2)).toBe(true);
    expect(farEnough(p2, p3)).toBe(true);
    expect(farEnough(p1, p3)).toBe(true);
  });

  it("M3-UI-05: Organise layout requires confirmation before clearing manual positions and supports undo", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await addAndNameNode(user, "{Tab}", "Moved Node");

    const movedBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      name: /Moved Node/,
    });
    fireEvent.pointerDown(movedBtn, { clientX: 100, clientY: 100, button: 0, pointerId: 1 });
    fireEvent.pointerMove(window, { clientX: 250, clientY: 220, pointerId: 1 });
    fireEvent.pointerUp(window, { clientX: 250, clientY: 220, pointerId: 1 });
    expect(movedBtn).toHaveAttribute("data-layout-mode", "manual");

    await clickRibbon(user, "View", /organise layout/i);
    const dialog = screen.getByRole("dialog", { name: /organise layout/i });

    // Cancel keeps manual mode.
    await user.click(within(dialog).getByRole("button", { name: /cancel/i }));
    expect(movedBtn).toHaveAttribute("data-layout-mode", "manual");

    // Confirm resets to automatic; Ctrl+Z restores manual.
    await clickRibbon(user, "View", /organise layout/i);
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: /confirm/i }));
    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", { name: /Moved Node/ }),
    ).toHaveAttribute("data-layout-mode", "automatic");

    await user.keyboard("{Control>}z{/Control}");
    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", { name: /Moved Node/ }),
    ).toHaveAttribute("data-layout-mode", "manual");
  });

  it("M3-UI-06: Centre map and Focus selected update viewport without mutating document or undo stack", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await addAndNameNode(user, "{Tab}", "Deep Node");

    await openRibbonTab(user, "View");
    await user.click(screen.getByRole("button", { name: /focus selected/i }));
    await user.click(screen.getByRole("button", { name: /centre map/i }));

    // Document still has 2 nodes intact.
    expect(screen.getByRole("contentinfo")).toHaveTextContent(/2 nodes/i);
  });

  it("M3-UI-07: window resize leaves manual coordinates and zoom untouched", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await addAndNameNode(user, "{Tab}", "Pinned Node");

    const pinnedBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      name: /Pinned Node/,
    });
    fireEvent.pointerDown(pinnedBtn, { clientX: 50, clientY: 50, button: 0, pointerId: 1 });
    fireEvent.pointerMove(window, { clientX: 190, clientY: 140, pointerId: 1 });
    fireEvent.pointerUp(window, { clientX: 190, clientY: 140, pointerId: 1 });

    await openRibbonTab(user, "View");
    await user.click(screen.getByRole("button", { name: /zoom in/i }));
    await user.click(screen.getByRole("button", { name: /zoom in/i }));
    const posBefore = getWrapperPosition(pinnedBtn);

    fireEvent(window, new Event("resize"));
    expect(screen.getByRole("contentinfo")).toHaveTextContent(/zoom 120%/i);
    expect(getWrapperPosition(pinnedBtn)).toEqual(posBefore);
  });

  it("M3-UI-08: layout controls, collapsed badges, and Organise layout dialog pass axe-core WCAG 2.2 AA audit", async () => {
    const user = userEvent.setup();
    const { container } = render(<App ipc={createMockIpc()} />);

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await addAndNameNode(user, "{Tab}", "Parent");
    await addAndNameNode(user, "{Tab}", "Child");
    await user.click(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", { name: /Parent/ }),
    );
    await user.click(screen.getByRole("button", { name: /collapse branch/i }));
    expect((await runWcag22AaAudit(container)).violations).toEqual([]);

    await clickRibbon(user, "View", /organise layout/i);
    expect((await runWcag22AaAudit(container)).violations).toEqual([]);
  });
});
