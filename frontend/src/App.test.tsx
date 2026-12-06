import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { App } from "./App";

describe("foundation workstation", () => {
  it("renders its title and the actual foundation milestone", () => {
    const screen = renderToStaticMarkup(<App />);

    expect(screen).toContain("<h1>Autonomy, duly authorized.</h1>");
    expect(screen).toContain("Current milestone · M0");
    expect(screen).toContain("Foundation &amp; Architecture");
    expect(screen).toContain(
      "Security enforcement and MCP mediation are unavailable in M0.",
    );
  });

  it("links keyboard navigation to the main landmark", () => {
    const screen = renderToStaticMarkup(<App />);

    expect(screen).toContain('href="#main"');
    expect(screen).toMatch(/<main\b[^>]*\bid="main"[^>]*\btabindex="-1"/i);
  });
});
