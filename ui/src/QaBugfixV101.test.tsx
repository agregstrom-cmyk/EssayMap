import { readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import mainTsx from "./main.tsx?raw";

const stylesCss = readFileSync("src/styles.css", "utf8");
import App from "./App";
import type { EssayMapIpc } from "./ipc/client";
import {
  addChildNode,
  computeRadialLayout,
  createInitialEssayMap,
  moveNodeSubtree,
  projectMainOutline,
  resolveManualCollisions,
  sanitiseDocumentForSerialization,
  setNodeCollapsed,
} from "./state/mapState";

function createSpyIpc(): EssayMapIpc {
  return {
    exportDocx: vi.fn(async () => ({
      success: true,
      message: "Exported Word (.docx) successfully.",
      warnings: [],
    })),
    exportStructured: vi.fn(async () => ({
      success: true,
      message: "Exported structured file successfully.",
      warnings: [],
    })),
    exportPng: vi.fn(async () => ({
      success: true,
      message: "Exported PNG successfully.",
      warnings: [],
    })),
    savePackage: vi.fn(async () => ({
      success: true,
      filename: "Essay.essaymap",
      message: 'Saved "Essay.essaymap" locally.',
    })),
    openPackage: vi.fn(async () => null),
    autosaveMap: vi.fn(async () => ({
      status: "saved" as const,
      savedAt: new Date().toISOString(),
    })),
    listRecoveries: vi.fn(async () => []),
    resolveRecovery: vi.fn(async () => {}),
    listVersions: vi.fn(async () => []),
    createVersion: vi.fn(async (_docId, documentJson, trigger, label) => ({
      versionId: "v1",
      timestamp: new Date().toISOString(),
      trigger,
      label,
      nodeCount: 1,
      documentJson,
    })),
    listLibrary: vi.fn(async () => ({
      defaultFolder: "Documents\\EssayMap",
      customFolders: [],
      maps: [],
      recents: [],
    })),
    searchLibrary: vi.fn(async () => []),
  };
}

async function selectRibbonTab(
  user: ReturnType<typeof userEvent.setup>,
  tabName: "File" | "Home" | "Insert" | "View" | "Export",
) {
  const tabs = screen.getByRole("tablist", { name: /ribbon sections/i });
  await user.click(within(tabs).getByRole("tab", { name: tabName }));
}

describe("EssayMap v1.0.1 Manual QA Bugfixes & Quick Wins", () => {
  it("QA-FIX-01: strips previewUrl from attachments before serialization and forwards binary assetsBase64", async () => {
    const user = userEvent.setup();
    const ipc = createSpyIpc();

    // Direct unit check on sanitiseDocumentForSerialization.
    const rawDoc = createInitialEssayMap("Attachment Test");
    rawDoc.nodes[0].attachments = [
      {
        id: "att_1",
        kind: "image",
        filename: "diagram.png",
        assetPath: "assets/att_1-diagram.png",
        mimeType: "image/png",
        sizeBytes: 4,
        altText: "Diagram",
        previewUrl: "blob:http://localhost/1234",
      },
    ];
    const sanitised = sanitiseDocumentForSerialization(rawDoc);
    expect(sanitised.nodes[0].attachments?.[0]).not.toHaveProperty("previewUrl");
    expect(sanitised.nodes[0].attachments?.[0]?.assetPath).toBe("assets/att_1-diagram.png");

    // End-to-end UI check: attach PNG, export to Word, verify no previewUrl in documentJson & assetsBase64 passed.
    render(<App ipc={ipc} />);
    const fileInput = screen.getByLabelText(/attach image or file/i);
    const pngFile = new File([new Uint8Array([0x89, 0x50, 0x4e, 0x47])], "chart.png", {
      type: "image/png",
    });
    await user.upload(fileInput, pngFile);

    await selectRibbonTab(user, "Export");
    await user.click(screen.getByRole("button", { name: /export to word/i }));

    await waitFor(() => {
      expect(ipc.exportDocx).toHaveBeenCalledTimes(1);
    });
    const payload = (ipc.exportDocx as ReturnType<typeof vi.fn>).mock.calls[0][0];
    expect(payload.documentJson).not.toContain("previewUrl");
    expect(payload.assetsBase64).toBeDefined();
    expect(Object.keys(payload.assetsBase64 ?? {}).length).toBeGreaterThanOrEqual(1);
  });

  it("QA-FIX-02: bundles @fontsource/opendyslexic and inherits font-family across form controls", () => {
    expect(mainTsx).toContain("@fontsource/opendyslexic");
    expect(stylesCss).toMatch(/button[\s\S]*font-family:\s*inherit/i);
  });

  it("QA-FIX-03: text scaling (100%-200%) scales Mind Map nodes and Ribbon controls", async () => {
    const user = userEvent.setup();
    expect(stylesCss).toMatch(/button[\s\S]*font-size:\s*inherit/i);

    render(<App ipc={createSpyIpc()} />);
    await selectRibbonTab(user, "File");
    await user.click(screen.getByRole("button", { name: /options/i }));
    const dialog = screen.getByRole("dialog", { name: /application options/i });
    await user.selectOptions(within(dialog).getByLabelText(/text size/i), "150");
    await user.click(within(dialog).getByRole("button", { name: /confirm/i }));

    const shell = document.querySelector(".essaymap-shell") as HTMLElement;
    expect(shell.style.getPropertyValue("--text-scale")).toBe("1.5");
    expect(shell.getAttribute("data-text-scale")).toBe("150");
  });

  it("QA-FIX-04: respects system dark colour scheme on first launch and styles native controls with theme tokens", () => {
    const originalMatchMedia = window.matchMedia;
    window.matchMedia = vi.fn().mockImplementation((query: string) => ({
      matches: query === "(prefers-color-scheme: dark)",
      media: query,
      onchange: null,
      addListener: vi.fn(),
      removeListener: vi.fn(),
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
      dispatchEvent: vi.fn(),
    }));
    try {
      render(<App ipc={createSpyIpc()} />);
      const shell = document.querySelector(".essaymap-shell") as HTMLElement;
      expect(shell).toHaveAttribute("data-theme", "dark");
    } finally {
      window.matchMedia = originalMatchMedia;
    }

    expect(stylesCss).toMatch(/input,\s*[\r\n\s]*select,\s*[\r\n\s]*textarea[\s\S]*background:\s*var\(--bg-surface\)/i);
  });

  it("QA-FIX-05: connectors use overflow: visible SVG and high-contrast --edge-colour tokens", () => {
    expect(stylesCss).toMatch(/\.map-edges-svg[\s\S]*overflow:\s*visible/);
    expect(stylesCss).toContain("--edge-colour:");
    expect(stylesCss).toMatch(/\.map-edge-line[\s\S]*stroke:\s*var\(--edge-colour\)/);
  });

  it("QA-FIX-06: clicking File, Home, Insert, View, and Export Ribbon tabs filters visible Ribbon commands", async () => {
    const user = userEvent.setup();
    render(<App ipc={createSpyIpc()} />);

    // Default tab is Home: Add child visible, Export to Word hidden.
    expect(screen.getByRole("button", { name: /add child/i })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /export to word/i })).not.toBeInTheDocument();

    // Switch to Export tab: Export to Word visible, Add child hidden.
    await selectRibbonTab(user, "Export");
    expect(screen.getByRole("button", { name: /export to word/i })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /add child/i })).not.toBeInTheDocument();

    // Switch to File tab: Save .essaymap & Options visible, Export to Word hidden.
    await selectRibbonTab(user, "File");
    expect(screen.getByRole("button", { name: /save \.essaymap/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /options/i })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /export to word/i })).not.toBeInTheDocument();

    // Switch to View tab: Switch view & Organise layout visible.
    await selectRibbonTab(user, "View");
    expect(screen.getByRole("button", { name: /switch view/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /organise layout/i })).toBeInTheDocument();
  });

  it("QA-FIX-07: Collapse/Expand works in Outline View and ArrowLeft/ArrowRight collapse/expand branches", async () => {
    const user = userEvent.setup();

    // Unit check: projectMainOutline respects collapsedNodeIds.
    let doc = createInitialEssayMap("Root");
    const c1 = addChildNode(doc, doc.rootNodeId, "Branch A");
    doc = c1.doc;
    const c2 = addChildNode(doc, c1.newNodeId, "Leaf A1");
    doc = c2.doc;
    expect(projectMainOutline(doc)).toHaveLength(3);
    const collapsedDoc = setNodeCollapsed(doc, c1.newNodeId, true);
    const collapsedItems = projectMainOutline(collapsedDoc);
    expect(collapsedItems).toHaveLength(2);
    expect(collapsedItems[1].isCollapsed).toBe(true);
    expect(collapsedItems[1].hiddenDescendantCount).toBe(1);

    // Interactive Outline View check with ArrowLeft / ArrowRight & Collapse button.
    render(<App ipc={createSpyIpc()} />);
    await user.click(screen.getByRole("button", { name: /add child/i }));
    await user.click(screen.getByRole("button", { name: /add child/i }));

    await selectRibbonTab(user, "View");
    await user.click(screen.getByRole("button", { name: /switch view/i }));

    const treeItems = screen.getAllByRole("treeitem");
    expect(treeItems).toHaveLength(3);

    // Select middle branch (level 2) and press ArrowLeft to collapse its child.
    await user.click(treeItems[1]);
    await user.keyboard("{ArrowLeft}");

    await waitFor(() => {
      expect(screen.getAllByRole("treeitem")).toHaveLength(2);
      expect(screen.getAllByRole("treeitem")[1]).toHaveAttribute("aria-expanded", "false");
    });

    // Press ArrowRight to expand it back.
    await user.keyboard("{ArrowRight}");
    await waitFor(() => {
      expect(screen.getAllByRole("treeitem")).toHaveLength(3);
      expect(screen.getAllByRole("treeitem")[1]).toHaveAttribute("aria-expanded", "true");
    });
  });

  it("QA-FIX-08: dragging a node shows live visual movement during pointermove before pointerup", async () => {
    const user = userEvent.setup();
    render(<App ipc={createSpyIpc()} />);
    await user.click(screen.getByRole("button", { name: /add child/i }));

    const childBtn = screen.getByRole("button", { name: /new idea/i });
    const wrapper = childBtn.closest(".map-node-wrapper") as HTMLElement;
    const beforeLeft = Number.parseFloat(wrapper.style.left);

    fireEvent.pointerDown(childBtn, { button: 0, clientX: 200, clientY: 200 });
    fireEvent.pointerMove(window, { clientX: 280, clientY: 240 });

    const duringLeft = Number.parseFloat(wrapper.style.left);
    expect(duringLeft).toBeGreaterThan(beforeLeft + 50);

    fireEvent.pointerUp(window, { clientX: 280, clientY: 240 });
    const afterLeft = Number.parseFloat(wrapper.style.left);
    expect(afterLeft).toBeGreaterThan(beforeLeft + 50);
  });

  it("QA-FIX-09: middle-click and drag on map canvas pans viewport and prevents default autoscroll", () => {
    render(<App ipc={createSpyIpc()} />);
    const canvas = screen.getByTestId("map-view-canvas");
    const stage = canvas.querySelector(".map-viewport-stage") as HTMLElement;
    const initialTransform = stage.style.transform;

    const downEvt = new MouseEvent("mousedown", {
      button: 1,
      clientX: 300,
      clientY: 250,
      bubbles: true,
      cancelable: true,
    });
    const notCancelled = canvas.dispatchEvent(downEvt);
    expect(notCancelled).toBe(false); // preventDefault() called so Edge autoscroll cannot scroll Node Inspector

    fireEvent.pointerDown(canvas, { button: 1, clientX: 300, clientY: 250 });
    fireEvent.pointerMove(window, { clientX: 390, clientY: 310 });
    fireEvent.pointerUp(window, { clientX: 390, clientY: 310 });

    expect(stage.style.transform).not.toBe(initialTransform);
    expect(stage.style.transform).toContain("90px");
    expect(stage.style.transform).toContain("60px");
  });

  it("QA-FIX-10: adding children at 200% text scale and near manual nodes produces zero bounding-box overlaps", () => {
    let doc = createInitialEssayMap("Main Essay Thesis Title");
    const first = addChildNode(doc, doc.rootNodeId, "A very long first argument heading");
    doc = first.doc;
    for (let i = 0; i < 6; i += 1) {
      doc = addChildNode(doc, doc.rootNodeId, `Supporting evidence section ${i + 1}`).doc;
    }
    // Drag first child manually near another child, then add a new sibling and resolve collisions.
    doc = moveNodeSubtree(doc, first.newNodeId, 0, 50);
    doc = addChildNode(doc, doc.rootNodeId, "Newly added overlapping candidate").doc;
    doc = resolveManualCollisions(doc, 2.0);

    const positioned = computeRadialLayout(doc, true, 2.0);
    for (let i = 0; i < positioned.length; i += 1) {
      for (let j = i + 1; j < positioned.length; j += 1) {
        const a = positioned[i].bounds;
        const b = positioned[j].bounds;
        const overlaps =
          a.x < b.x + b.width &&
          a.x + a.width > b.x &&
          a.y < b.y + b.height &&
          a.y + a.height > b.y;
        expect(overlaps).toBe(false);
      }
    }
  });

  it("QA-FIX-11: typing a printable character on a selected node starts inline title editing seeded with that character", async () => {
    const user = userEvent.setup();
    render(<App ipc={createSpyIpc()} />);

    const rootBtn = screen.getByRole("button", { name: /untitled essay/i });
    await user.click(rootBtn);
    await user.keyboard("H");

    const input = screen.getByRole("textbox", { name: /node text/i }) as HTMLInputElement;
    expect(input.value).toBe("H");

    await user.keyboard("istory{Enter}");
    expect(screen.getByRole("button", { name: /history/i })).toBeInTheDocument();
  });

  it("QA-FIX-12: Outline View renders hierarchical guide lines and passes axe-core WCAG 2.2 AA", async () => {
    const user = userEvent.setup();
    const { container } = render(<App ipc={createSpyIpc()} />);

    await user.click(screen.getByRole("button", { name: /add child/i }));
    await user.click(screen.getByRole("button", { name: /add child/i }));

    await selectRibbonTab(user, "View");
    await user.click(screen.getByRole("button", { name: /switch view/i }));

    const items = screen.getAllByRole("treeitem");
    expect(items[0]).toHaveAttribute("data-has-children", "true");
    expect(items[1]).toHaveAttribute("data-level", "2");
    expect(items[1].querySelector(".outline-branch-guide")).toBeTruthy();

    const results = await axe.run(container);
    expect(results.violations).toHaveLength(0);
  });
});
