import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "./App";
import { runWcag22AaAudit } from "./test/setup";

describe("M0-A11Y: Minimal App Shell landmarks and WCAG 2.2 AA audit", () => {
  it("M0-A11Y-01: exposes all five semantic workspace landmarks with accessible UK English labels", () => {
    render(<App />);

    expect(screen.getByRole("banner")).toBeInTheDocument();
    expect(screen.getByRole("navigation", { name: /open maps/i })).toBeInTheDocument();
    expect(screen.getByRole("main")).toBeInTheDocument();
    expect(screen.getByRole("complementary", { name: /node inspector/i })).toBeInTheDocument();
    expect(screen.getByRole("contentinfo")).toBeInTheDocument();
  });

  it("M0-A11Y-02: passes axe-core WCAG 2.2 Level AA audit with zero violations", async () => {
    const { container } = render(<App />);
    const results = await runWcag22AaAudit(container);

    expect(results.violations).toEqual([]);
  });
});
