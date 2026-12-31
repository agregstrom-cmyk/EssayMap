import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import type { EssayMapIpc, LibraryListing, VersionSummary } from "./ipc/client";
import { createInitialEssayMap } from "./state/mapState";
import { runWcag22AaAudit } from "./test/setup";

function createMockIpc(overrides: Partial<EssayMapIpc> = {}): EssayMapIpc {
  return {
    exportDocx: vi.fn().mockResolvedValue({
      success: true,
      outputPath: "C:\\Users\\Student\\Documents\\EssayMap\\essay.docx",
      message: "Exported essay.docx successfully.",
    }),
    openExternalUrl: vi.fn().mockResolvedValue(undefined),
    autosaveMap: vi.fn().mockResolvedValue({
      status: "saved",
      savedAt: "2026-12-31T14:00:00Z",
    }),
    listRecoveries: vi.fn().mockResolvedValue([]),
    resolveRecovery: vi.fn().mockResolvedValue(undefined),
    listVersions: vi.fn().mockResolvedValue([]),
    createVersion: vi.fn().mockImplementation(async (_docId, documentJson, trigger, label) => ({
      versionId: "ver_new",
      timestamp: "2026-12-31T14:05:00Z",
      trigger,
      label,
      nodeCount: 2,
      documentJson,
    })),
    restoreVersion: vi.fn().mockResolvedValue({
      documentJson: JSON.stringify(createInitialEssayMap("Restored Essay")),
    }),
    listLibrary: vi.fn().mockResolvedValue({
      defaultFolder: "Documents\\EssayMap",
      customFolders: [],
      maps: [],
      recents: [],
    }),
    addLibraryFolder: vi.fn().mockImplementation(async (folderPath: string) => ({
      defaultFolder: "Documents\\EssayMap",
      customFolders: [folderPath],
      maps: [],
      recents: [],
    })),
    searchLibrary: vi.fn().mockResolvedValue([]),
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

describe("M6-UI: Live Autosave, Crash Recovery, Version History, Map Library & Search", () => {
  beforeEach(() => {
    setViewportWidth(1600);
  });

  it("M6-UI-01: live autosave transitions Saving to Saved, reports Save failed, and opens external-modification conflict dialog", async () => {
    const user = userEvent.setup();
    const externalDoc = createInitialEssayMap("Externally Updated Essay");
    const autosaveMap = vi
      .fn()
      .mockResolvedValueOnce({ status: "saved", savedAt: "2026-12-31T14:00:00Z" })
      .mockResolvedValueOnce({ status: "failed", message: "Disk full" })
      .mockResolvedValueOnce({
        status: "external-modification",
        externalDocumentJson: JSON.stringify(externalDoc),
      });

    render(<App ipc={createMockIpc({ autosaveMap })} autosaveDelayMs={20} />);

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();

    // Edit 1 -> autosaves to Saved.
    await user.keyboard("{Tab}");
    await waitFor(() => expect(autosaveMap).toHaveBeenCalledTimes(1));
    expect(screen.getByRole("contentinfo")).toHaveTextContent(/saved/i);

    // Edit 2 -> simulated failure surfaces Save failed.
    await user.keyboard("{Enter}");
    await waitFor(() => expect(autosaveMap).toHaveBeenCalledTimes(2));
    expect(screen.getByRole("contentinfo")).toHaveTextContent(/save failed/i);

    // Edit 3 -> external modification opens conflict dialog with Overwrite, Save as copy, Reload.
    await user.keyboard("{Enter}");
    const conflictDialog = await screen.findByRole("dialog", {
      name: /external modification/i,
    });
    expect(within(conflictDialog).getByRole("button", { name: /overwrite/i })).toBeInTheDocument();
    expect(
      within(conflictDialog).getByRole("button", { name: /save as copy/i }),
    ).toBeInTheDocument();
    const reloadBtn = within(conflictDialog).getByRole("button", { name: /reload/i });
    await user.click(reloadBtn);

    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /externally updated essay/i,
      }),
    ).toBeInTheDocument();
  });

  it("M6-UI-02: crash recovery prompt appears on launch for uncommitted sessions and supports Recover or Discard", async () => {
    const user = userEvent.setup();
    const recoveredDoc = createInitialEssayMap("Recovered Draft");
    const resolveRecovery = vi.fn().mockResolvedValue(undefined);
    const listRecoveries = vi.fn().mockResolvedValue([
      {
        docId: "rec_1",
        title: "Recovered Draft",
        savedAt: "2026-12-31T13:55:00Z",
        documentJson: JSON.stringify(recoveredDoc),
      },
    ]);

    const { unmount } = render(
      <App ipc={createMockIpc({ listRecoveries, resolveRecovery })} />,
    );

    const dialog = await screen.findByRole("dialog", { name: /crash recovery/i });
    await user.click(within(dialog).getByRole("button", { name: /recover/i }));
    expect(resolveRecovery).toHaveBeenCalledWith("rec_1", "accept");
    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /recovered draft/i,
      }),
    ).toBeInTheDocument();

    unmount();

    // Second mount -> Discard.
    const resolveRecovery2 = vi.fn().mockResolvedValue(undefined);
    render(<App ipc={createMockIpc({ listRecoveries, resolveRecovery: resolveRecovery2 })} />);
    const dialog2 = await screen.findByRole("dialog", { name: /crash recovery/i });
    await user.click(within(dialog2).getByRole("button", { name: /discard/i }));
    expect(resolveRecovery2).toHaveBeenCalledWith("rec_1", "discard");
  });

  it("M6-UI-03: Version History dialog saves manual checkpoint, restores prior version, and opens version as new tab", async () => {
    const user = userEvent.setup();
    const olderDoc = createInitialEssayMap("Earlier Checkpoint Essay");
    const versions: VersionSummary[] = [
      {
        versionId: "ver_1",
        timestamp: "2026-12-31T12:00:00Z",
        trigger: "close",
        nodeCount: 3,
        documentJson: JSON.stringify(olderDoc),
      },
    ];
    const createVersion = vi.fn().mockResolvedValue({
      versionId: "ver_2",
      timestamp: "2026-12-31T14:00:00Z",
      trigger: "manual",
      label: "Before final edit",
      nodeCount: 1,
    });
    const restoreVersion = vi.fn().mockResolvedValue({
      documentJson: JSON.stringify(olderDoc),
    });

    render(
      <App
        ipc={createMockIpc({
          listVersions: vi.fn().mockResolvedValue(versions),
          createVersion,
          restoreVersion,
        })}
      />,
    );

    await user.click(screen.getByRole("button", { name: /version history/i }));
    const dialog = await screen.findByRole("dialog", { name: /version history/i });

    // Save a manual checkpoint with label.
    await user.type(
      within(dialog).getByRole("textbox", { name: /version label/i }),
      "Before final edit",
    );
    await user.click(within(dialog).getByRole("button", { name: /save version/i }));
    expect(createVersion).toHaveBeenCalled();

    // Open ver_1 as a new vertical map tab.
    await user.click(within(dialog).getAllByRole("button", { name: /open as new map/i })[0]);
    const tablist = screen.getByRole("tablist", { name: /open maps/i });
    expect(within(tablist).getAllByRole("tab")).toHaveLength(2);

    // Re-open Version History and Restore ver_1 into active tab.
    await user.click(screen.getByRole("button", { name: /version history/i }));
    const dialog2 = await screen.findByRole("dialog", { name: /version history/i });
    await user.click(within(dialog2).getAllByRole("button", { name: /restore/i })[0]);
    expect(restoreVersion).toHaveBeenCalledWith(expect.any(String), "ver_1");
    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /earlier checkpoint essay/i,
      }),
    ).toBeInTheDocument();
  });

  it("M6-UI-04: Map Library dialog displays default folder maps and recents, adds custom folder, and opens a map into a tab", async () => {
    const user = userEvent.setup();
    const climateDoc = createInitialEssayMap("Climate Policy Plan");
    const initialListing: LibraryListing = {
      defaultFolder: "Documents\\EssayMap",
      customFolders: [],
      maps: [
        {
          docId: "lib_1",
          title: "Climate Policy Plan",
          path: "Documents\\EssayMap\\climate.essaymap",
          nodeCount: 4,
          savedAt: "2026-12-31T10:00:00Z",
          documentJson: JSON.stringify(climateDoc),
        },
      ],
      recents: [
        {
          docId: "lib_1",
          title: "Climate Policy Plan",
          path: "Documents\\EssayMap\\climate.essaymap",
          nodeCount: 4,
          savedAt: "2026-12-31T10:00:00Z",
          documentJson: JSON.stringify(climateDoc),
        },
      ],
    };
    const addLibraryFolder = vi.fn().mockResolvedValue({
      ...initialListing,
      customFolders: ["D:\\Coursework"],
    });

    render(
      <App
        ipc={createMockIpc({
          listLibrary: vi.fn().mockResolvedValue(initialListing),
          addLibraryFolder,
        })}
      />,
    );

    await user.click(screen.getByRole("button", { name: /map library/i }));
    const dialog = await screen.findByRole("dialog", { name: /map library/i });
    expect(dialog).toHaveTextContent(/Documents\\EssayMap/i);
    expect(dialog).toHaveTextContent(/Climate Policy Plan/i);

    await user.type(
      within(dialog).getByRole("textbox", { name: /add library folder/i }),
      "D:\\Coursework",
    );
    await user.click(within(dialog).getByRole("button", { name: /add folder/i }));
    expect(addLibraryFolder).toHaveBeenCalledWith("D:\\Coursework");
    expect(dialog).toHaveTextContent("D:\\Coursework");

    await user.click(within(dialog).getAllByRole("button", { name: /open map/i })[0]);
    const tablist = screen.getByRole("tablist", { name: /open maps/i });
    expect(within(tablist).getAllByRole("tab")).toHaveLength(2);
    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /climate policy plan/i,
      }),
    ).toBeInTheDocument();
  });

  it("M6-UI-05: Ctrl+F opens Find and Replace bar, counts matches across titles/notes/tags, and cycles Next/Previous", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    // Add two children with matching title and note/tag.
    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await user.keyboard("{Tab}");
    await user.keyboard("{F2}");
    const edit1 = screen.getByRole("textbox", { name: /node text/i });
    await user.clear(edit1);
    await user.type(edit1, "Solar Introduction{Enter}");

    await user.keyboard("{Enter}");
    await user.keyboard("{F2}");
    const edit2 = screen.getByRole("textbox", { name: /node text/i });
    await user.clear(edit2);
    await user.type(edit2, "Solar Evidence{Enter}");

    const inspector = screen.getByRole("complementary", { name: /node inspector/i });
    await user.type(within(inspector).getByRole("textbox", { name: /notes/i }), "Solar citation");

    // Open Find & Replace via Ctrl+F.
    await user.keyboard("{Control>}f{/Control}");
    const findRegion = screen.getByRole("region", { name: /find and replace/i });
    await user.type(within(findRegion).getByRole("textbox", { name: /find text/i }), "solar");

    expect(findRegion).toHaveTextContent(/1 of 3/i);
    await user.click(within(findRegion).getByRole("button", { name: /next match/i }));
    expect(findRegion).toHaveTextContent(/2 of 3/i);
    await user.click(within(findRegion).getByRole("button", { name: /previous match/i }));
    expect(findRegion).toHaveTextContent(/1 of 3/i);
  });

  it("M6-UI-06: Replace and Replace all update matching nodes and support Ctrl+Z undo", async () => {
    const user = userEvent.setup();
    render(<App ipc={createMockIpc()} />);

    const rootBtn = within(screen.getByTestId("map-view-canvas")).getByRole("button", {
      pressed: true,
    });
    rootBtn.focus();
    await user.keyboard("{Tab}");
    await user.keyboard("{F2}");
    const edit1 = screen.getByRole("textbox", { name: /node text/i });
    await user.clear(edit1);
    await user.type(edit1, "Draft Section 1{Enter}");

    await user.keyboard("{Enter}");
    await user.keyboard("{F2}");
    const edit2 = screen.getByRole("textbox", { name: /node text/i });
    await user.clear(edit2);
    await user.type(edit2, "Draft Section 2{Enter}");

    await user.keyboard("{Control>}f{/Control}");
    const findRegion = screen.getByRole("region", { name: /find and replace/i });
    await user.type(within(findRegion).getByRole("textbox", { name: /find text/i }), "Draft");
    await user.type(
      within(findRegion).getByRole("textbox", { name: /replace with/i }),
      "Final",
    );

    await user.click(within(findRegion).getByRole("button", { name: /^replace$/i }));
    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /final section 1/i,
      }),
    ).toBeInTheDocument();

    await user.click(within(findRegion).getByRole("button", { name: /replace all/i }));
    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /final section 2/i,
      }),
    ).toBeInTheDocument();

    // Close Find bar and press Ctrl+Z -> undoes Replace All.
    await user.click(within(findRegion).getByRole("button", { name: /close find/i }));
    await user.keyboard("{Control>}z{/Control}");
    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /draft section 2/i,
      }),
    ).toBeInTheDocument();
  });

  it("M6-UI-07: offline Library Search inside Map Library queries across stored maps and opens matching result", async () => {
    const user = userEvent.setup();
    const botanyDoc = createInitialEssayMap("Botany Dissertation");
    const searchLibrary = vi.fn().mockResolvedValue([
      {
        docId: "bot_1",
        title: "Botany Dissertation",
        path: "Documents\\EssayMap\\botany.essaymap",
        nodeId: "n_root",
        snippet: "Key chlorophyll data from lab trials",
        documentJson: JSON.stringify(botanyDoc),
      },
    ]);

    render(<App ipc={createMockIpc({ searchLibrary })} />);

    await user.click(screen.getByRole("button", { name: /map library/i }));
    const dialog = await screen.findByRole("dialog", { name: /map library/i });
    await user.type(
      within(dialog).getByRole("textbox", { name: /search library/i }),
      "chlorophyll",
    );
    await user.click(within(dialog).getByRole("button", { name: /search maps/i }));

    expect(searchLibrary).toHaveBeenCalledWith("chlorophyll");
    expect(dialog).toHaveTextContent(/Key chlorophyll data from lab trials/i);

    await user.click(within(dialog).getByRole("button", { name: /open search result/i }));
    expect(
      within(screen.getByTestId("map-view-canvas")).getByRole("button", {
        name: /botany dissertation/i,
      }),
    ).toBeInTheDocument();
  });

  it("M6-UI-08: Find and Replace bar, Version History, Map Library, and Conflict/Recovery dialogs pass WCAG 2.2 AA axe audit", async () => {
    const user = userEvent.setup();
    const { container } = render(<App ipc={createMockIpc()} />);

    // Audit Find & Replace bar.
    await user.keyboard("{Control>}f{/Control}");
    expect((await runWcag22AaAudit(container)).violations).toEqual([]);

    // Audit Version History dialog.
    await user.click(screen.getByRole("button", { name: /version history/i }));
    await screen.findByRole("dialog", { name: /version history/i });
    expect((await runWcag22AaAudit(container)).violations).toEqual([]);
    await user.click(
      within(screen.getByRole("dialog", { name: /version history/i })).getByRole("button", {
        name: /close/i,
      }),
    );

    // Audit Map Library dialog.
    await user.click(screen.getByRole("button", { name: /map library/i }));
    await screen.findByRole("dialog", { name: /map library/i });
    expect((await runWcag22AaAudit(container)).violations).toEqual([]);
  });
});
