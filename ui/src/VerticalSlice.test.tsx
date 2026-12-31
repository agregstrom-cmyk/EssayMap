import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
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

describe("M1-UI: Synchronised Radial Map View & Outline View Vertical Slice", () => {
  it("M1-UI-01: renders radial Map View and toggles to Outline View via button and Ctrl+Shift+O", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const main = screen.getByRole("main");
    expect(within(main).getByTestId("map-view-canvas")).toBeInTheDocument();
    expect(screen.getByRole("contentinfo")).toHaveTextContent(/map view/i);

    await user.click(screen.getByRole("button", { name: /switch view/i }));
    expect(within(main).getByRole("tree")).toBeInTheDocument();
    expect(screen.getByRole("contentinfo")).toHaveTextContent(/outline view/i);

    await user.keyboard("{Control>}{Shift>}O{/Shift}{/Control}");
    expect(within(main).getByTestId("map-view-canvas")).toBeInTheDocument();
    expect(screen.getByRole("contentinfo")).toHaveTextContent(/map view/i);
  });

  it("M1-UI-02: preserves selected node across Map View and Outline View switches", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    // Add a child node from root in Map View so we can select it explicitly.
    const mapCanvas = screen.getByTestId("map-view-canvas");
    const rootNode = within(mapCanvas).getByRole("button", { pressed: true });
    rootNode.focus();
    await user.keyboard("{Tab}");

    const selectedInMap = within(mapCanvas).getByRole("button", { pressed: true });
    const selectedId = selectedInMap.getAttribute("data-node-id");
    expect(selectedId).toBeTruthy();

    await user.click(screen.getByRole("button", { name: /switch view/i }));
    const selectedInOutline = screen.getByRole("treeitem", { selected: true });
    expect(selectedInOutline.getAttribute("data-node-id")).toBe(selectedId);

    // Switch back to Map View and verify same node remains selected.
    await user.click(screen.getByRole("button", { name: /switch view/i }));
    const reselectedInMap = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    expect(reselectedInMap.getAttribute("data-node-id")).toBe(selectedId);
  });

  it("M1-UI-03: synchronises node creation (Tab/Enter) and edits (F2) between Map View and Outline View", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const mapCanvas = screen.getByTestId("map-view-canvas");
    const rootBtn = within(mapCanvas).getByRole("button", { pressed: true });
    rootBtn.focus();

    // Add child with Tab, edit its text with F2 + typing + Enter.
    await user.keyboard("{Tab}");
    await user.keyboard("{F2}");
    const editInput = screen.getByRole("textbox", { name: /node text/i });
    await user.clear(editInput);
    await user.type(editInput, "Climate impacts agriculture{Enter}");

    // Add sibling with Enter and edit its text.
    const argBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      name: /climate impacts agriculture/i,
    });
    argBtn.focus();
    await user.keyboard("{Enter}");
    await user.keyboard("{F2}");
    const siblingInput = screen.getByRole("textbox", { name: /node text/i });
    await user.clear(siblingInput);
    await user.type(siblingInput, "Policy incentives matter{Enter}");

    // Switch to Outline View and confirm both nodes appear in order.
    await user.click(screen.getByRole("button", { name: /switch view/i }));
    const items = screen.getAllByRole("treeitem");
    expect(items.map((el) => el.textContent)).toEqual(
      expect.arrayContaining([
        expect.stringContaining("Climate impacts agriculture"),
        expect.stringContaining("Policy incentives matter"),
      ]),
    );
  });

  it("M1-UI-04: Outline View exposes semantic ARIA tree with level, posinset, and setsize", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await user.keyboard("{Tab}");
    await user.keyboard("{Enter}");

    await user.click(screen.getByRole("button", { name: /switch view/i }));
    const tree = screen.getByRole("tree");
    const items = within(tree).getAllByRole("treeitem");
    expect(items.length).toBe(3);

    expect(items[0]).toHaveAttribute("aria-level", "1");
    expect(items[0]).toHaveAttribute("aria-posinset", "1");
    expect(items[0]).toHaveAttribute("aria-setsize", "1");

    expect(items[1]).toHaveAttribute("aria-level", "2");
    expect(items[1]).toHaveAttribute("aria-posinset", "1");
    expect(items[1]).toHaveAttribute("aria-setsize", "2");

    expect(items[2]).toHaveAttribute("aria-level", "2");
    expect(items[2]).toHaveAttribute("aria-posinset", "2");
    expect(items[2]).toHaveAttribute("aria-setsize", "2");
  });

  it("M1-UI-05: Ribbon Export to Word triggers IPC command and announces status", async () => {
    const user = userEvent.setup();
    const ipc = createMockIpc();
    render(<App ipc={ipc} />);

    await user.click(screen.getByRole("button", { name: /export to word/i }));
    expect(ipc.exportDocx).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("status")).toHaveTextContent(/exported essay\.docx successfully/i);
  });

  it("M1-UI-06: both Map View and Outline View pass axe-core WCAG 2.2 AA audit", async () => {
    const user = userEvent.setup();
    const { container } = render(<App ipc={createMockIpc()} />);

    const mapAudit = await runWcag22AaAudit(container);
    expect(mapAudit.violations).toEqual([]);

    await user.click(screen.getByRole("button", { name: /switch view/i }));
    const outlineAudit = await runWcag22AaAudit(container);
    expect(outlineAudit.violations).toEqual([]);
  });
});
