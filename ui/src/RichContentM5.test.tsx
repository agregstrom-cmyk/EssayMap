import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import type { EssayMapIpc } from "./ipc/client";
import { runWcag22AaAudit } from "./test/setup";

function createMockIpc(): EssayMapIpc & { openExternalUrl: ReturnType<typeof vi.fn> } {
  return {
    exportDocx: vi.fn().mockResolvedValue({
      success: true,
      outputPath: "C:\\Users\\Student\\Documents\\EssayMap\\essay.docx",
      message: "Exported essay.docx successfully.",
    }),
    openExternalUrl: vi.fn().mockResolvedValue(undefined),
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

describe("M5-UI: Rich-Text Notes, Hyperlinks, Node Styling, Curated 16 Icons, Tags & Image Lightbox", () => {
  beforeEach(() => {
    setViewportWidth(1600);
  });

  it("M5-UI-01: edits rich-text note formatting and synchronises plain note and Outline Has notes indicator", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const inspector = screen.getByRole("complementary", { name: /node inspector/i });
    const boldToggle = within(inspector).getByRole("button", { name: /bold note text/i });
    const italicToggle = within(inspector).getByRole("button", { name: /italic note text/i });

    await user.click(boldToggle);
    expect(boldToggle).toHaveAttribute("aria-pressed", "true");
    await user.click(italicToggle);
    expect(italicToggle).toHaveAttribute("aria-pressed", "true");

    const noteBox = within(inspector).getByRole("textbox", { name: /notes/i });
    await user.type(noteBox, "Key thesis evidence");

    const preview = within(inspector).getByTestId("note-rich-preview");
    expect(preview.querySelector("strong")).toHaveTextContent("Key thesis evidence");
    expect(preview.querySelector("em")).toHaveTextContent("Key thesis evidence");

    // Switch to Outline View -> root item announces "Has notes".
    await user.click(screen.getByRole("button", { name: /switch view/i }));
    const mainTree = screen.getByRole("tree", { name: /outline view/i });
    expect(within(mainTree).getAllByRole("treeitem")[0]).toHaveTextContent(/Has notes/i);
  });

  it("M5-UI-02: opens validated hyperlinks via IPC opener and rejects unsafe URL schemes with plain UK English alert", async () => {
    const user = userEvent.setup();
    const ipc = createMockIpc();
    render(<App ipc={ipc} />);

    const inspector = screen.getByRole("complementary", { name: /node inspector/i });
    const urlInput = within(inspector).getByRole("textbox", { name: /hyperlink url/i });
    const labelInput = within(inspector).getByRole("textbox", { name: /hyperlink label/i });
    const addLinkBtn = within(inspector).getByRole("button", { name: /add hyperlink/i });

    // Attempt unsafe URL -> rejected with role="alert", never opened.
    await user.type(urlInput, "javascript:alert(1)");
    await user.click(addLinkBtn);
    expect(within(inspector).getByRole("alert")).toHaveTextContent(/http|https|mailto/i);
    expect(ipc.openExternalUrl).not.toHaveBeenCalled();

    // Add valid HTTPS URL and click it -> invokes ipc.openExternalUrl.
    await user.clear(urlInput);
    await user.type(urlInput, "https://example.ac.uk/source");
    await user.type(labelInput, "Primary Source");
    await user.click(addLinkBtn);

    expect(within(inspector).queryByRole("alert")).not.toBeInTheDocument();
    const linkBtn = within(inspector).getByRole("link", { name: /primary source/i });
    await user.click(linkBtn);
    expect(ipc.openExternalUrl).toHaveBeenCalledWith("https://example.ac.uk/source");
  });

  it("M5-UI-03: applies node-level styling (shape, alignment, font size, colours) and supports Ctrl+Z undo", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const inspector = screen.getByRole("complementary", { name: /node inspector/i });
    await user.selectOptions(
      within(inspector).getByRole("combobox", { name: /node shape/i }),
      "pill",
    );
    await user.selectOptions(
      within(inspector).getByRole("combobox", { name: /text alignment/i }),
      "centre",
    );
    const fontSizeInput = within(inspector).getByRole("spinbutton", { name: /node font size/i });
    await user.clear(fontSizeInput);
    await user.type(fontSizeInput, "18");

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      name: /untitled essay/i,
    });
    expect(rootBtn).toHaveAttribute("data-shape", "pill");
    expect(rootBtn).toHaveAttribute("data-alignment", "centre");
    expect(rootBtn.style.fontSize).toBe("18px");

    // Focus canvas node and press Ctrl+Z -> undoes font size change.
    rootBtn.focus();
    await user.keyboard("{Control>}z{/Control}");
    expect(rootBtn.style.fontSize).not.toBe("18px");
  });

  it("M5-UI-04: curated 16-icon picker assigns and clears accessible UK English node icons", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const inspector = screen.getByRole("complementary", { name: /node inspector/i });
    const iconSelect = within(inspector).getByRole("combobox", { name: /node icon/i });

    // 1 "None" option + 16 curated built-in icons = 17 options.
    const options = within(iconSelect).getAllByRole("option");
    expect(options).toHaveLength(17);

    await user.selectOptions(iconSelect, "evidence");
    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      name: /untitled essay/i,
    });
    expect(rootBtn).toHaveAttribute("data-icon", "evidence");
    expect(rootBtn).toHaveTextContent(/evidence \/ data/i);

    // Outline View also announces the curated icon label.
    await user.click(screen.getByRole("button", { name: /switch view/i }));
    expect(screen.getByRole("treeitem", { selected: true })).toHaveTextContent(/evidence \/ data/i);

    // Clear icon back to None.
    await user.selectOptions(iconSelect, "");
    await user.click(screen.getByRole("button", { name: /switch view/i }));
    const updatedRoot = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      name: /untitled essay/i,
    });
    expect(updatedRoot).not.toHaveAttribute("data-icon");
  });

  it("M5-UI-05: adds and removes deduplicated node tags in Node Inspector with undo/redo", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const inspector = screen.getByRole("complementary", { name: /node inspector/i });
    const tagInput = within(inspector).getByRole("textbox", { name: /add tag/i });
    const addTagBtn = within(inspector).getByRole("button", { name: /add tag/i });

    await user.type(tagInput, "Primary source");
    await user.click(addTagBtn);
    await user.type(tagInput, "primary source");
    await user.click(addTagBtn);
    await user.type(tagInput, "Chapter 1");
    await user.click(addTagBtn);

    const tagList = within(inspector).getByRole("list", { name: /node tags/i });
    expect(within(tagList).getAllByRole("listitem")).toHaveLength(2);

    await user.click(within(tagList).getByRole("button", { name: /remove tag chapter 1/i }));
    expect(within(tagList).getAllByRole("listitem")).toHaveLength(1);

    // Undo restores "Chapter 1" tag.
    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      name: /untitled essay/i,
    });
    rootBtn.focus();
    await user.keyboard("{Control>}z{/Control}");
    expect(within(tagList).getAllByRole("listitem")).toHaveLength(2);
  });

  it("M5-UI-06: attached images never render inline on canvas nodes and appear as clickable image icons in Notes/Inspector", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const inspector = screen.getByRole("complementary", { name: /node inspector/i });
    const altInput = within(inspector).getByRole("textbox", { name: /image alt text/i });
    await user.type(altInput, "Climate chart");

    const fileInput = within(inspector).getByLabelText(/attach image or file/i);
    const pngFile = new File([new Uint8Array([137, 80, 78, 71])], "chart.png", {
      type: "image/png",
    });
    await user.upload(fileInput, pngFile);

    // Canvas node MUST NOT render inline <img>.
    const canvas = screen.getByTestId("map-view-canvas");
    expect(canvas.querySelectorAll("img")).toHaveLength(0);

    // Inspector shows clickable image icon button.
    const imageIconBtn = within(inspector).getByRole("button", {
      name: /view attached image: chart\.png/i,
    });
    expect(imageIconBtn).toBeInTheDocument();

    // Oversized file (> 25 MB) is rejected with plain UK English alert.
    const hugeFile = new File(["x"], "huge.png", { type: "image/png" });
    Object.defineProperty(hugeFile, "size", { value: 26_214_401 });
    await user.upload(fileInput, hugeFile);
    expect(within(inspector).getByRole("alert")).toHaveTextContent(/25 MB/i);
  });

  it("M5-UI-07: Image Lightbox Modal opens on icon click, closes via clickable Close button or Escape, and restores focus", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const inspector = screen.getByRole("complementary", { name: /node inspector/i });
    const altInput = within(inspector).getByRole("textbox", { name: /image alt text/i });
    await user.type(altInput, "Climate chart");

    const fileInput = within(inspector).getByLabelText(/attach image or file/i);
    const pngFile = new File([new Uint8Array([137, 80, 78, 71])], "chart.png", {
      type: "image/png",
    });
    await user.upload(fileInput, pngFile);

    const imageIconBtn = within(inspector).getByRole("button", {
      name: /view attached image: chart\.png/i,
    });

    // Open lightbox via click.
    await user.click(imageIconBtn);
    const lightbox = screen.getByRole("dialog", { name: /chart\.png/i });
    expect(lightbox).toHaveAttribute("aria-modal", "true");
    expect(within(lightbox).getByRole("img", { name: /climate chart/i })).toBeInTheDocument();

    // Close via clickable Close button -> restores focus to triggering image icon button.
    await user.click(within(lightbox).getByRole("button", { name: /close image preview/i }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(document.activeElement).toBe(imageIconBtn);

    // Re-open and close via Escape -> restores focus to triggering image icon button.
    await user.click(imageIconBtn);
    expect(screen.getByRole("dialog", { name: /chart\.png/i })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(document.activeElement).toBe(imageIconBtn);
  });

  it("M5-UI-08: rich-text controls, 16-icon picker, tags, attachments, and open Image Lightbox Modal pass WCAG 2.2 AA axe audit", async () => {
    const user = userEvent.setup();
    const { container } = render(<App ipc={createMockIpc()} />);

    const inspector = screen.getByRole("complementary", { name: /node inspector/i });
    await user.selectOptions(within(inspector).getByRole("combobox", { name: /node icon/i }), "thesis");
    await user.type(within(inspector).getByRole("textbox", { name: /add tag/i }), "Intro");
    await user.click(within(inspector).getByRole("button", { name: /add tag/i }));

    const fileInput = within(inspector).getByLabelText(/attach image or file/i);
    const pngFile = new File([new Uint8Array([137, 80, 78, 71])], "diagram.png", {
      type: "image/png",
    });
    await user.upload(fileInput, pngFile);

    // Audit workspace with rich controls + attached image icon.
    expect((await runWcag22AaAudit(container)).violations).toEqual([]);

    // Open Image Lightbox Modal and audit again.
    await user.click(
      within(inspector).getByRole("button", { name: /view attached image: diagram\.png/i }),
    );
    expect((await runWcag22AaAudit(container)).violations).toEqual([]);
  });
});
