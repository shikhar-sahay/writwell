import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { App } from "./App";

describe("static operator workstation", () => {
  it("renders its title and the implemented contract milestone", () => {
    const screen = renderToStaticMarkup(<App />);

    expect(screen).toContain("<h1>Autonomy, duly authorized.</h1>");
    expect(screen).toContain("Current milestone · M1");
    expect(screen).toContain("Contract Compiler &amp; Authorization Engine");
    expect(screen).toContain("MCP mediation is planned for M2.");
  });

  it("links keyboard navigation to the main landmark", () => {
    const screen = renderToStaticMarkup(<App />);

    expect(screen).toContain('href="#main"');
    expect(screen).toMatch(/<main\b[^>]*\bid="main"[^>]*\btabindex="-1"/i);
  });
});
