import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ApiError, object, operator, records } from "./api";
import { App, SignIn } from "./App";
import { ReplayResult, VerificationResult } from "./analysis";
import { EvidenceResult } from "./evidence";
import { Badge, Table } from "./ui";

describe("connected workstation presentation", () => {
  it("holds protected navigation until authentication resolves", () => {
    const screen = renderToStaticMarkup(<App />);
    expect(screen).toContain("Connecting to the workstation");
    expect(screen).not.toContain("Live Sessions");
  });
  it("has an accessible password field and founding brand", () => {
    const screen = renderToStaticMarkup(<SignIn connect={async () => {}} />);
    expect(screen).toContain('type="password"');
    expect(screen).toContain("Workstation code");
    expect(screen).toContain('id="main"');
    expect(screen).toContain("Autonomy,");
  });
  it("validates the protected response and typed data shapes", () => {
    expect(() => operator({ csrf: "invalid", expires_at: 20 })).toThrow();
    expect(operator({ csrf: "a".repeat(64), expires_at: 20 }).expires_at).toBe(
      20,
    );
    expect(object("not an object")).toEqual({});
    expect(records([{ a: 1 }, 5])).toEqual([{ a: 1 }]);
    expect(new ApiError(409, "stale review").status).toBe(409);
  });
  it("preserves replay divergence and hypothetical outcome labels", () => {
    const screen = renderToStaticMarkup(
      <ReplayResult
        result={{
          status: "compared",
          first_divergence: 3,
          assumptions: "Hypothetical authorization only.",
          comparisons: [
            {
              sequence: 3,
              original: { verdict: "allow" },
              recomputed: { verdict: "deny" },
              recorded_execution: "success",
              context: "hypothetical_continuation",
              alternative_execution: "hypothetical_or_unknown",
            },
          ],
        }}
      />,
    );
    expect(screen).toContain("Receipt 3");
    expect(screen).toContain("hypothetical continuation");
    expect(screen).toContain("success");
  });
  it("reports invalid evidence and incomplete coverage plainly", () => {
    const invalid = renderToStaticMarkup(
      <EvidenceResult
        result={{
          coverage: "invalid",
          error: "signature",
          message: "Invalid signature.",
        }}
      />,
    );
    const incomplete = renderToStaticMarkup(
      <EvidenceResult
        result={{
          coverage: "valid_prefix_incomplete_checkpoint",
          completeness_limit: "Missing suffix.",
        }}
      />,
    );
    expect(invalid).toContain('role="alert"');
    expect(incomplete).toContain("Missing suffix.");
  });
  it("presents inconclusive model results and unavailable records without invented values", () => {
    expect(
      renderToStaticMarkup(
        <VerificationResult
          result={{ status: "inconclusive_resource_limit", explored_states: 1 }}
        />,
      ),
    ).toContain("inconclusive resource limit");
    expect(
      renderToStaticMarkup(
        <Table rows={[]} name="Approvals" identity={() => "id"} columns={[]} />,
      ),
    ).toContain("No records match");
    expect(renderToStaticMarkup(<Badge value="recovered_unknown" />)).toContain(
      "recovered unknown",
    );
  });
});
