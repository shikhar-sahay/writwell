import { type FormEvent, useState } from "react";
import {
  api,
  display,
  formatted,
  human,
  numeric,
  object,
  type RecordData,
  records,
  saveJson,
  text,
  useResource,
} from "./api";
import { ArtifactInputs } from "./evidence";
import { JobState, useJob } from "./jobs";
import { Editor, ResourceState, type WorkspaceProps } from "./operations";
import {
  Badge,
  Details,
  Digest,
  JsonView,
  Link,
  Notice,
  Page,
  Panel,
  Table,
} from "./ui";

export default function Analysis(props: WorkspaceProps) {
  const result = props.path.startsWith("/verification/results/")
    ? props.path.split("/")[3]
    : undefined;
  if (result) return <StoredResult id={result} epoch={props.epoch} />;
  return props.path.startsWith("/replay") ? (
    <Replay {...props} />
  ) : (
    <Verification {...props} />
  );
}

function Replay({ session, epoch }: WorkspaceProps) {
  const live = useResource("/runtime", epoch);
  const connected = live.data?.connection === "connected" && !live.error;
  const [bundle, setBundle] = useState("");
  const [keyText, setKey] = useState("");
  const [checkpoint, setCheckpoint] = useState("");
  const [contract, setContract] = useState("");
  const [mode, setMode] = useState("baseline");
  const [error, setError] = useState("");
  const controller = useJob(session);
  const result =
    controller.job?.status === "completed"
      ? object(controller.job.result)
      : undefined;
  function submit(event: FormEvent) {
    event.preventDefault();
    controller.run({
      kind: "replay",
      bundle,
      key: keyText,
      checkpoint: checkpoint.trim() ? checkpoint : null,
      contract,
      mode,
    });
  }
  async function load(kind: "trace" | "contract" | "key") {
    setError("");
    try {
      if (kind === "trace") setBundle(formatted(await api("/evidence/bundle")));
      if (kind === "contract")
        setContract(text((await api("/contracts/active")).source, ""));
      if (kind === "key") setKey(formatted(await api("/evidence/key")));
    } catch (error) {
      setError(
        error instanceof Error
          ? error.message
          : "Live data unavailable. Import local artifacts instead.",
      );
    }
  }
  return (
    <Page
      eyebrow="Policy analysis"
      title="Replay Lab"
      layout="replay-workspace"
      description="Recompute recorded authorization decisions and compare alternative policy without executing any tool."
    >
      <Panel title="Trace and trust" className="analysis-input">
        <div className="panel-actions">
          <button
            type="button"
            className="button secondary"
            disabled={!connected}
            onClick={() => load("trace")}
          >
            Load live trace
          </button>
          <button
            type="button"
            className="button secondary"
            disabled={!connected}
            onClick={() => load("key")}
          >
            Select live public key
          </button>
          <button
            type="button"
            className="button secondary"
            disabled={!connected}
            onClick={() => load("contract")}
          >
            Load active contract
          </button>
        </div>
        <Notice>
          Replay needs signed authorization metadata. Evidence-only capture
          cannot reproduce redacted inputs.
        </Notice>
        <form className="form-stack" onSubmit={submit}>
          <ArtifactInputs
            {...{
              bundle,
              setBundle,
              keyText,
              setKey,
              checkpoint,
              setCheckpoint,
            }}
          />
          <label>
            Replay mode
            <select
              value={mode}
              onChange={(event) => setMode(event.target.value)}
            >
              <option value="baseline">Baseline replay</option>
              <option value="independent">Independent comparison</option>
              <option value="sequential">Sequential counterfactual</option>
            </select>
          </label>
          <Editor
            label="Contract YAML"
            value={contract}
            changed={setContract}
            rows={7}
          />
          <div className="actions">
            <button
              className="button"
              type="submit"
              disabled={
                controller.pending ||
                controller.submitting ||
                ![bundle, keyText, contract].every((field) => field.trim())
              }
            >
              Run replay
            </button>
          </div>
          {error && <Notice kind="error">{error}</Notice>}
          <JobState controller={controller} />
        </form>
      </Panel>
      {result && <ReplayResult result={result} />}
    </Page>
  );
}

export function ReplayResult({ result }: { result: RecordData }) {
  const rows = records(result.comparisons);
  const [offset, setOffset] = useState(0);
  const divergence = numeric(result.first_divergence);
  return (
    <>
      <Panel
        title="Replay result"
        className="inspector"
        aside={<Badge value={result.status} />}
      >
        <Details
          items={[
            ["Mode", human(result.mode)],
            ["Trace coverage", human(result.verified_coverage)],
            ["Evaluations", display(rows.length)],
            [
              "First divergence",
              divergence === undefined
                ? "None reported"
                : `Receipt ${divergence}`,
            ],
            [
              "Original contract",
              <Digest
                key="Original contract"
                value={result.original_contract}
              />,
            ],
            [
              "Evaluated contract",
              <Digest
                key="Evaluated contract"
                value={result.evaluated_contract}
              />,
            ],
          ]}
        />
        {typeof result.finding === "string" && (
          <Notice kind="pending">{human(result.finding)}</Notice>
        )}
        <Notice>{text(result.assumptions)}</Notice>
        <div className="panel-actions">
          <button
            className="button secondary"
            type="button"
            onClick={() => saveJson("writwell-replay.json", result)}
          >
            Export replay report
          </button>
        </div>
      </Panel>
      <Panel title="Decision comparison" className="decision-comparison">
        {divergence !== undefined && (
          <div className="panel-actions">
            <button
              type="button"
              className="button secondary"
              onClick={() => {
                const index = rows.findIndex(
                  (row) => row.sequence === divergence,
                );
                if (index >= 0) setOffset(Math.floor(index / 25) * 25);
              }}
            >
              Show first divergence
            </button>
          </div>
        )}
        <Table
          name="Decision comparison"
          rows={rows.slice(offset, offset + 25)}
          identity={(row) => display(row.sequence)}
          columns={[
            {
              heading: "Receipt",
              render: (row) => (
                <code>
                  {display(row.sequence)}
                  {row.sequence === divergence ? " · first divergence" : ""}
                </code>
              ),
            },
            {
              heading: "Recorded",
              render: (row) => <Decision choice={object(row.original)} />,
            },
            {
              heading: "Recomputed",
              render: (row) => <Decision choice={object(row.recomputed)} />,
            },
            {
              heading: "Recorded outcome",
              render: (row) => human(row.recorded_execution),
            },
            {
              heading: "Analysis context",
              render: (row) => (
                <>
                  <Badge value={row.context} />
                  <small>{human(row.alternative_execution)}</small>
                </>
              ),
            },
          ]}
        />
        {rows.length > 25 && (
          <div className="pagination">
            <button
              className="button secondary"
              type="button"
              disabled={offset === 0}
              onClick={() => setOffset(Math.max(0, offset - 25))}
            >
              Previous decisions
            </button>
            <span className="small">
              {offset + 1}–{Math.min(offset + 25, rows.length)} of {rows.length}
            </span>
            <button
              className="button secondary"
              type="button"
              disabled={offset + 25 >= rows.length}
              onClick={() => setOffset(offset + 25)}
            >
              Next decisions
            </button>
          </div>
        )}
      </Panel>
    </>
  );
}

function Decision({ choice }: { choice: RecordData }) {
  return (
    <>
      <Badge value={choice.verdict} />
      <small>{human(choice.reason)}</small>
      <small>
        {display(choice.consumed)} / {display(choice.budget)} ·{" "}
        {human(choice.confidentiality)}
      </small>
    </>
  );
}

function Verification({ session }: WorkspaceProps) {
  const [scenario, setScenario] = useState("");
  const [depth, setDepth] = useState("");
  const [states, setStates] = useState("");
  const [transitions, setTransitions] = useState("");
  const [error, setError] = useState("");
  const [scenarioInfo, setScenarioInfo] = useState("");
  const [loadingExample, setLoadingExample] = useState(false);
  const [invariant, setInvariant] = useState("budget_safety");
  const [counterexample, setCounterexample] = useState("");
  const controller = useJob(session);
  const result =
    controller.job?.status === "completed"
      ? object(controller.job.result)
      : undefined;
  const canAnalyze =
    !loadingExample &&
    Boolean(scenario.trim()) &&
    !controller.pending &&
    !controller.submitting;
  async function load(safe: boolean) {
    setLoadingExample(true);
    setScenarioInfo("");
    setError("");
    try {
      const example = await api("/verification/example");
      if (safe)
        example.contract = text(example.contract).replace(
          "public-drop: confidential",
          "public-drop: public",
        );
      setScenario(formatted(example));
      setScenarioInfo(
        safe
          ? "Restrictive synthetic policy loaded."
          : "Over-permissive synthetic policy loaded.",
      );
    } catch (error) {
      setError(
        error instanceof Error ? error.message : "The example is unavailable.",
      );
    } finally {
      setLoadingExample(false);
    }
  }
  function submit(event: FormEvent) {
    event.preventDefault();
    if (!canAnalyze) return;
    setError("");
    let bounds = null;
    if (depth || states || transitions) {
      try {
        const parsed: unknown = JSON.parse(scenario);
        const defaults = object(object(parsed).bounds);
        bounds = {
          depth: depth ? Number(depth) : defaults.depth,
          states: states ? Number(states) : defaults.states,
          transitions: transitions ? Number(transitions) : defaults.transitions,
        };
      } catch {
        setError("Supply a valid JSON scenario before setting bounds.");
        return;
      }
    }
    controller.run({ kind: "check_scenario", scenario, bounds });
  }
  const artifact = object(result?.counterexample);
  return (
    <Page
      eyebrow="Policy analysis"
      title="Verification"
      layout="verification-workspace"
      description="Explore a finite authorization model and reproduce the shortest reported invariant violation."
    >
      <Panel title="Verification scenario" className="analysis-input">
        <div className="panel-actions">
          <button
            className="button secondary"
            type="button"
            disabled={loadingExample}
            onClick={() => load(false)}
          >
            Load insecure example
          </button>
          <button
            className="button secondary"
            type="button"
            disabled={loadingExample}
            onClick={() => load(true)}
          >
            Load restrictive example
          </button>
        </div>
        {loadingExample && <Notice>Loading verification example…</Notice>}
        {scenarioInfo && <Notice>{scenarioInfo}</Notice>}
        <form className="form-stack" onSubmit={submit}>
          <Editor
            label="Scenario JSON"
            value={scenario}
            changed={setScenario}
            max={128 * 1024}
            rows={10}
          />
          <div className="actions">
            <label>
              Built-in invariant
              <select
                value={invariant}
                onChange={(event) => setInvariant(event.target.value)}
              >
                {[
                  "authorization_safety",
                  "explicit_deny_precedence",
                  "budget_safety",
                  "approval_necessity",
                  "single_use_approval",
                  "approval_binding",
                  "confidentiality_monotonicity",
                  "destination_clearance",
                  "session_termination",
                  "duplicate_protection",
                  "recovery_safety",
                ].map((name) => (
                  <option key={name} value={name}>
                    {human(name)}
                  </option>
                ))}
              </select>
            </label>
            <button
              className="button secondary"
              type="button"
              disabled={!scenario.trim()}
              onClick={() => {
                setError("");
                try {
                  const draft: unknown = JSON.parse(scenario);
                  const parsed = object(draft);
                  if (!Array.isArray(parsed.invariants))
                    throw new Error("No invariant list");
                  const current = records(parsed.invariants);
                  if (
                    !current.some((property) => property.kind === invariant)
                  ) {
                    setScenario(
                      formatted({
                        ...parsed,
                        invariants: [...current, { kind: invariant }],
                      }),
                    );
                  }
                } catch {
                  setError(
                    "Supply valid scenario JSON with an invariants list.",
                  );
                }
              }}
            >
              Add to scenario
            </button>
          </div>
          <div className="three-fields">
            <label>
              Maximum depth
              <input
                type="number"
                min="0"
                max="32"
                value={depth}
                onChange={(event) => setDepth(event.target.value)}
                placeholder="Scenario bound"
              />
            </label>
            <label>
              Maximum states
              <input
                type="number"
                min="1"
                max="50000"
                value={states}
                onChange={(event) => setStates(event.target.value)}
                placeholder="Scenario bound"
              />
            </label>
            <label>
              Maximum transitions
              <input
                type="number"
                min="1"
                max="500000"
                value={transitions}
                onChange={(event) => setTransitions(event.target.value)}
                placeholder="Scenario bound"
              />
            </label>
          </div>
          <div className="actions">
            <button className="button" type="submit" disabled={!canAnalyze}>
              Run bounded check
            </button>
            <button
              className="button secondary"
              type="button"
              disabled={!canAnalyze}
              onClick={() =>
                controller.run({ kind: "validate_scenario", scenario })
              }
            >
              Validate scenario
            </button>
          </div>
          {error && <Notice kind="error">{error}</Notice>}
          <JobState controller={controller} />
        </form>
      </Panel>
      {result && <VerificationResult result={result} />}
      {result && (
        <Link
          className="analysis-result-link"
          href={`/verification/results/${text(controller.job?.id)}`}
        >
          Open stored result
        </Link>
      )}
      {typeof artifact.identity === "string" && (
        <Panel title="Counterexample" className="counterexample-panel">
          <Counterexample artifact={artifact} />
          <div className="panel-actions">
            <button
              className="button secondary"
              type="button"
              onClick={() => saveJson("writwell-counterexample.json", artifact)}
            >
              Export counterexample
            </button>
            <button
              className="button"
              type="button"
              disabled={controller.pending || result?.status === "reproduced"}
              onClick={() =>
                controller.run({
                  kind: "reproduce",
                  counterexample: formatted(artifact),
                })
              }
            >
              Reproduce counterexample
            </button>
          </div>
        </Panel>
      )}
      <Panel title="Reproduce an imported counterexample">
        <div className="form-stack">
          <Editor
            label="Counterexample JSON"
            value={counterexample}
            changed={setCounterexample}
            max={256 * 1024}
            rows={4}
          />
          <div className="actions">
            <button
              className="button secondary"
              type="button"
              disabled={
                !counterexample.trim() ||
                controller.pending ||
                controller.submitting
              }
              onClick={() =>
                controller.run({ kind: "reproduce", counterexample })
              }
            >
              Reproduce imported trace
            </button>
          </div>
        </div>
      </Panel>
    </Page>
  );
}

function StoredResult({ id, epoch }: { id: string; epoch: number }) {
  const result = useResource(`/jobs/${encodeURIComponent(id)}`, epoch);
  return (
    <Page
      eyebrow="Verification / Result"
      title="Stored verification result"
      actions={<Link href="/verification">Back to verification</Link>}
    >
      <ResourceState state={result}>
        {(job) => {
          const data = object(job.result);
          const artifact = object(data.counterexample);
          return job.status === "completed" ? (
            <>
              <VerificationResult result={data} />
              {typeof artifact.identity === "string" && (
                <Panel title="Counterexample">
                  <Counterexample artifact={artifact} />
                </Panel>
              )}
            </>
          ) : (
            <Notice>{human(job.status)}</Notice>
          );
        }}
      </ResourceState>
    </Page>
  );
}

export function VerificationResult({ result }: { result: RecordData }) {
  return (
    <Panel
      title="Verification result"
      className="inspector"
      aside={<Badge value={result.status} />}
    >
      <Details
        items={[
          ["Result", human(result.status)],
          ["States explored", display(result.explored_states)],
          ["Transition attempts", display(result.explored_transitions)],
          ["Reached depth", display(result.max_reached_depth)],
          ["Termination", human(result.termination)],
          [
            "Model",
            <Digest key="Model" value={result.scenario ?? result.identity} />,
          ],
        ]}
      />
      {typeof result.limitations === "string" && (
        <Notice
          kind={
            text(result.status).includes("inconclusive") ? "pending" : "plain"
          }
        >
          {result.limitations}
        </Notice>
      )}
      {result.effective_bounds != null && (
        <details className="raw">
          <summary>Effective bounds and checked invariants</summary>
          <JsonView
            value={{
              bounds: result.effective_bounds,
              invariants: result.checked_invariants,
            }}
          />
        </details>
      )}
      {result.status === "valid_scenario" && <JsonView value={result.bounds} />}
    </Panel>
  );
}

function Counterexample({ artifact }: { artifact: RecordData }) {
  const trace = object(artifact.trace);
  const steps = records(trace.steps);
  const operations = records(object(trace.scenario).requests);
  return (
    <>
      <Details
        items={[
          ["Artifact", <Digest key="Artifact" value={artifact.identity} />],
          ["Violated invariant", human(object(trace.invariant).kind)],
          ["Depth", display(steps.length)],
        ]}
      />
      <details className="raw">
        <summary>Initial modeled state</summary>
        <JsonView value={trace.initial} />
      </details>
      <ol className="counter-steps">
        {steps.map((row, index) => {
          const policy = object(object(row.state).policy);
          const [transition, requestIndex] =
            Object.entries(object(row.transition))[0] ?? [];
          const request = object(
            operations[numeric(requestIndex) ?? -1]?.request,
          );
          const selector = object(request.selector);
          return (
            <li
              key={formatted(row)}
              className={index + 1 === steps.length ? "violation" : ""}
            >
              <strong>
                {human(transition ?? row.transition)}
                {selector.tool !== undefined && (
                  <>
                    {" "}
                    · <code>{text(selector.tool)}</code> ·{" "}
                    <code>{text(selector.resource)}</code>
                  </>
                )}
              </strong>
              <p>
                Budget used {display(policy.consumed)} ·{" "}
                {human(policy.confidentiality)}
              </p>
              <details>
                <summary>
                  {index + 1 === steps.length
                    ? "Violating state"
                    : "Inspect transition"}
                </summary>
                <JsonView value={row} />
              </details>
            </li>
          );
        })}
      </ol>
      <Notice>
        {text(trace.explanation)}{" "}
        <Link href="/contracts">Inspect active policy</Link>
      </Notice>
    </>
  );
}
