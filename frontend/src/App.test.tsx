import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { App } from "./App";

describe("static operator workstation", () => {
  it("renders its title and the implemented gateway milestone", () => {
    const screen = renderToStaticMarkup(<App />);

    expect(screen).toContain("<h1>Autonomy, duly authorized.</h1>");
    expect(screen).toContain("Current milestone · M4");
    expect(screen).toContain("Evidence &amp; Verification");
    expect(screen).toContain("MCP 2026-07-28");
    expect(screen).toContain("verify evidence");
  });

  it("links keyboard navigation to the main landmark", () => {
    const screen = renderToStaticMarkup(<App />);

    expect(screen).toContain('href="#main"');
    expect(screen).toMatch(/<main\b[^>]*\bid="main"[^>]*\btabindex="-1"/i);
  });
});
