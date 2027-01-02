import { screen, within } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";

export type RibbonTabName = "File" | "Home" | "Insert" | "View" | "Export";

export async function openRibbonTab(
  user: UserEvent,
  tabName: RibbonTabName,
): Promise<void> {
  const tabs = screen.getByRole("tablist", { name: /ribbon sections/i });
  await user.click(within(tabs).getByRole("tab", { name: tabName }));
}

export async function clickRibbon(
  user: UserEvent,
  tabName: RibbonTabName,
  buttonName: RegExp,
): Promise<void> {
  await openRibbonTab(user, tabName);
  await user.click(screen.getByRole("button", { name: buttonName }));
}
