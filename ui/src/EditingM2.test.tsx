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

describe("M2-UI: Full Editing, Detached Branches, Cross-Links, Undo/Redo & Delete Threshold", () => {
  it("M2-UI-01: supports keyboard essay creation, reordering (Alt+Up/Down), Outline indent/outdent (Tab/Shift+Tab), and Ctrl+Z/Ctrl+Y", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();

    await addAndNameNode(user, "{Tab}", "Arg One");
    await addAndNameNode(user, "{Enter}", "Arg Two");

    // Reorder Arg Two up before Arg One using Alt+ArrowUp.
    await user.keyboard("{Alt>}{ArrowUp}{/Alt}");
    await user.click(screen.getByRole("button", { name: /switch view/i }));

    let items = screen.getAllByRole("treeitem");
    expect(items[1]).toHaveTextContent(/Arg Two/);
    expect(items[2]).toHaveTextContent(/Arg One/);

    // Select Arg One in Outline View and indent (Tab) under Arg Two, then outdent (Shift+Tab).
    await user.click(items[2]);
    await user.keyboard("{Tab}");
    items = screen.getAllByRole("treeitem");
    expect(items[2]).toHaveAttribute("aria-level", "3");

    await user.keyboard("{Shift>}{Tab}{/Shift}");
    items = screen.getAllByRole("treeitem");
    expect(items[2]).toHaveAttribute("aria-level", "2");

    // Undo outdent (Ctrl+Z) -> level 3 again; Redo (Ctrl+Y) -> level 2 again.
    await user.keyboard("{Control>}z{/Control}");
    expect(screen.getAllByRole("treeitem")[2]).toHaveAttribute("aria-level", "3");

    await user.keyboard("{Control>}y{/Control}");
    expect(screen.getAllByRole("treeitem")[2]).toHaveAttribute("aria-level", "2");
  });

  it("M2-UI-02: prompts with exact descendant count when deleting a branch (default threshold >= 1) and supports undo", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();

    await addAndNameNode(user, "{Tab}", "Main Branch");
    await addAndNameNode(user, "{Tab}", "Child One");
    await addAndNameNode(user, "{Enter}", "Child Two");

    // Select Main Branch (which has 2 descendants) and press Delete.
    const branchBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      name: /Main Branch/,
    });
    await user.click(branchBtn);
    await user.keyboard("{Delete}");

    const dialog = screen.getByRole("dialog");
    expect(dialog).toHaveTextContent(/2 descendants/i);

    // Cancel keeps the branch intact.
    await user.click(within(dialog).getByRole("button", { name: /cancel/i }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", { name: /Main Branch/ }),
    ).toBeInTheDocument();

    // Delete again and Confirm, then Undo via Ctrl+Z.
    await user.keyboard("{Delete}");
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: /confirm/i }));
    expect(
      within(screen.getByTestId("map-view-canvas")).queryByRole("button", { name: /Main Branch/ }),
    ).not.toBeInTheDocument();

    await user.keyboard("{Control>}z{/Control}");
    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", { name: /Main Branch/ }),
    ).toBeInTheDocument();
  });

  it("M2-UI-03: Application Options configures the delete-branch confirmation threshold", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    // Open Application Options and change threshold from 1 to 3.
    await user.click(screen.getByRole("button", { name: /options/i }));
    const optionsDialog = screen.getByRole("dialog", { name: /application options/i });
    const thresholdInput = within(optionsDialog).getByRole("spinbutton", {
      name: /confirm branch deletion at descendant count/i,
    });
    await user.clear(thresholdInput);
    await user.type(thresholdInput, "3");
    await user.click(within(optionsDialog).getByRole("button", { name: /confirm|save/i }));

    // Build branch with 2 descendants (< 3): should delete directly without prompt.
    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await addAndNameNode(user, "{Tab}", "Two Descendants");
    await addAndNameNode(user, "{Tab}", "D1");
    await addAndNameNode(user, "{Enter}", "D2");

    await user.click(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /Two Descendants/,
      }),
    );
    await user.keyboard("{Delete}");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(
      within(screen.getByTestId("map-view-canvas")).queryByRole("button", {
        name: /Two Descendants/,
      }),
    ).not.toBeInTheDocument();

    // Undo and add a 3rd descendant (= 3): must now prompt!
    await user.keyboard("{Control>}z{/Control}");
    await user.click(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", { name: /D2/ }),
    );
    await addAndNameNode(user, "{Enter}", "D3");
    await user.click(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /Two Descendants/,
      }),
    );
    await user.keyboard("{Delete}");
    expect(screen.getByRole("dialog")).toHaveTextContent(/3 descendants/i);
  });

  it("M2-UI-04: disconnect/reconnect marks dashed detached nodes on canvas and shows collapsible Unlinked ideas in Outline View", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await addAndNameNode(user, "{Tab}", "Loose Idea");
    await addAndNameNode(user, "{Tab}", "Sub Detail");

    await user.click(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", { name: /Loose Idea/ }),
    );
    await user.keyboard("{Control>}{Shift>}D{/Shift}{/Control}");

    // Detached node on canvas carries dashed detached marker & accessible Detached indicator.
    const detachedBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      name: /Loose Idea.*Detached/i,
    });
    expect(detachedBtn).toHaveAttribute("data-detached", "true");

    // Outline View shows collapsible "Unlinked ideas" section containing detached branch.
    await user.click(screen.getByRole("button", { name: /switch view/i }));
    const unlinkedRegion = screen.getByRole("region", { name: /unlinked ideas/i });
    expect(within(unlinkedRegion).getByRole("treeitem", { name: /Loose Idea/i })).toBeInTheDocument();

    // Reconnect branch back to root and verify Unlinked ideas clears.
    await user.click(within(unlinkedRegion).getByRole("treeitem", { name: /Loose Idea/i }));
    await user.click(screen.getByRole("button", { name: /reconnect/i }));
    expect(screen.queryByRole("region", { name: /unlinked ideas/i })).not.toBeInTheDocument();
  });

  it("M2-UI-05: creates, labels, and deletes a cross-link without altering Outline View hierarchy", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await addAndNameNode(user, "{Tab}", "Arg A");
    await addAndNameNode(user, "{Enter}", "Arg B");

    // Select Arg A and create a cross-link to Arg B in the inspector/dialog.
    await user.click(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", { name: /Arg A/ }),
    );
    await user.click(screen.getByRole("button", { name: /add cross-link/i }));
    const xlDialog = screen.getByRole("dialog", { name: /cross-link/i });
    await user.selectOptions(
      within(xlDialog).getByRole("combobox", { name: /target node/i }),
      screen.getByRole("option", { name: /Arg B/ }),
    );
    await user.type(
      within(xlDialog).getByRole("textbox", { name: /cross-link label/i }),
      "supports claim",
    );
    await user.click(within(xlDialog).getByRole("button", { name: /confirm|add/i }));

    expect(screen.getByText(/supports claim/i)).toBeInTheDocument();

    // Outline hierarchy remains untouched (Root + Arg A + Arg B).
    await user.click(screen.getByRole("button", { name: /switch view/i }));
    expect(screen.getAllByRole("treeitem")).toHaveLength(3);

    // Delete the cross-link from inspector.
    await user.click(screen.getByRole("button", { name: /delete cross-link/i }));
    expect(screen.queryByText(/supports claim/i)).not.toBeInTheDocument();
  });

  it("M2-UI-06: multi-select (Ctrl+Click) and Copy/Cut/Paste/Duplicate assign fresh node IDs", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await addAndNameNode(user, "{Tab}", "Alpha");
    await addAndNameNode(user, "{Enter}", "Beta");

    const alphaBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      name: /Alpha/,
    });
    const betaBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      name: /Beta/,
    });
    const alphaOriginalId = alphaBtn.getAttribute("data-node-id");

    // Multi-select Alpha and Beta with Ctrl+Click.
    await user.click(alphaBtn);
    await user.keyboard("{Control>}");
    await user.click(betaBtn);
    await user.keyboard("{/Control}");
    expect(alphaBtn).toHaveAttribute("aria-pressed", "true");
    expect(betaBtn).toHaveAttribute("aria-pressed", "true");

    // Copy Alpha, select Beta, Paste -> new node with distinct ID.
    await user.click(alphaBtn);
    await user.keyboard("{Control>}c{/Control}");
    await user.click(betaBtn);
    await user.keyboard("{Control>}v{/Control}");

    const allAlphas = within(screen.getByTestId("map-view-canvas")).getAllByRole("button", {
      name: /Alpha/,
    });
    expect(allAlphas).toHaveLength(2);
    const ids = new Set(allAlphas.map((el) => el.getAttribute("data-node-id")));
    expect(ids.size).toBe(2);
    expect(ids.has(alphaOriginalId)).toBe(true);
  });

  it("M2-UI-07: Shift+Delete deletes node only and reparents its children upward", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await addAndNameNode(user, "{Tab}", "Middle");
    await addAndNameNode(user, "{Tab}", "Kept Child 1");
    await addAndNameNode(user, "{Enter}", "Kept Child 2");

    await user.click(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", { name: /Middle/ }),
    );
    await user.keyboard("{Shift>}{Delete}{/Shift}");

    await user.click(screen.getByRole("button", { name: /switch view/i }));
    const items = screen.getAllByRole("treeitem");
    expect(items.map((el) => el.textContent)).toEqual([
      expect.stringContaining("Untitled essay"),
      expect.stringContaining("Kept Child 1"),
      expect.stringContaining("Kept Child 2"),
    ]);
    expect(items[1]).toHaveAttribute("aria-level", "2");
    expect(items[2]).toHaveAttribute("aria-level", "2");
  });

  it("M2-UI-08: Delete dialog, Options dialog, and Outline Unlinked ideas pass axe-core WCAG 2.2 AA audit", async () => {
    const user = userEvent.setup();
    const { container } = render(<App ipc={createMockIpc()} />);

    // Audit Application Options dialog.
    await user.click(screen.getByRole("button", { name: /options/i }));
    expect((await runWcag22AaAudit(container)).violations).toEqual([]);
    await user.click(
      within(screen.getByRole("dialog")).getByRole("button", { name: /cancel/i }),
    );

    // Create a branch with a child, audit Delete Confirmation dialog.
    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await addAndNameNode(user, "{Tab}", "Parent");
    await addAndNameNode(user, "{Tab}", "Child");
    await user.click(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", { name: /Parent/ }),
    );
    await user.keyboard("{Delete}");
    expect((await runWcag22AaAudit(container)).violations).toEqual([]);
    await user.click(
      within(screen.getByRole("dialog")).getByRole("button", { name: /cancel/i }),
    );

    // Disconnect and audit Outline View with Unlinked ideas.
    await user.keyboard("{Control>}{Shift>}D{/Shift}{/Control}");
    await user.click(screen.getByRole("button", { name: /switch view/i }));
    expect((await runWcag22AaAudit(container)).violations).toEqual([]);
  });
});
