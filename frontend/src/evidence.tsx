import { type FormEvent, useState } from "react";
import {
  display,
  human,
  numeric,
  object,
  type RecordData,
  records,
  text,
  time,
  useResource,
} from "./api";
import { JobState, useJob } from "./jobs";
import {
  Activity,
  Editor,
  Pager,
  ResourceState,
  type WorkspaceProps,
} from "./operations";
import {
  Badge,
  Details,
  Digest,
  JsonView,
  Link,
  Notice,
  Page,
  Panel,
} from "./ui";

const maximum = 7 * 1024 * 1024;

export default function Evidence(props: WorkspaceProps) {
  if (props.path === "/evidence/verify") return <VerifyEvidence {...props} />;
  const sequence = props.path.split("/")[3];
  return sequence ? (
    <ReceiptDetail sequence={sequence} epoch={props.epoch} />
  ) : (
    <Explorer epoch={props.epoch} />
  );
}

function Explorer({ epoch }: { epoch: number }) {
  const state = useResource("/runtime", epoch);
  const [kind, setKind] = useState("");
  const [request, setRequest] = useState(
    () => new URLSearchParams(window.location.search).get("request") ?? "",
  );
  const [filter, setFilter] = useState(() =>
    request ? `&request=${encodeURIComponent(request)}` : "",
  );
  const [verdict, setVerdict] = useState("");
  const [outcome, setOutcome] = useState("");
  const [session, setSession] = useState("");
  const [from, setFrom] = useState("");
  const [until, setUntil] = useState("");
  const [after, setAfter] = useState(0);
  const receipts = useResource(
    `/evidence/receipts?after=${after}${kind ? `&kind=${kind}` : ""}${filter}`,
    epoch,
  );
  const latest = object(state.data?.latest);
  const chain = object(latest.evidence);
  const head = object(chain.head);
  const connected = state.data?.connection === "connected";
  return (
    <Page
      eyebrow="Security records"
      title="Evidence"
      layout="evidence-workspace"
      description="Inspect the gateway’s signed history and verify coverage with independently retained trust inputs."
      actions={
        <Link href="/evidence/verify" className="button">
          Verify evidence
        </Link>
      }
    >
      <Panel title="Receipt explorer" className="receipt-ledger">
        <form
          className="filters"
          onSubmit={(event) => {
            event.preventDefault();
            setAfter(0);
            const filters = new URLSearchParams();
            for (const [name, value] of Object.entries({
              request: request.trim(),
              verdict,
              outcome,
              session: session.trim(),
              from,
              until,
            })) {
              if (value) filters.set(name, value);
            }
            setFilter(filters.size ? `&${filters}` : "");
          }}
        >
          <label>
            Event type
            <select
              value={kind}
              onChange={(event) => {
                setKind(event.target.value);
                setAfter(0);
              }}
            >
              <option value="">All events</option>
              {[
                "activation",
                "session",
                "authorization",
                "approval",
                "execution",
                "workflow_v1",
                "workflow_denied_v1",
                "management_v1",
                "management_denied_v1",
              ].map((name) => (
                <option key={name}>{name}</option>
              ))}
            </select>
          </label>
          <label>
            Exact request ID
            <input
              value={request}
              maxLength={64}
              onChange={(event) => setRequest(event.target.value)}
            />
          </label>
          <button className="button secondary" type="submit">
            Filter receipts
          </button>
          <details className="filter-details">
            <summary>Advanced filters</summary>
            <div className="filters">
              <label>
                Session ID
                <input
                  maxLength={64}
                  value={session}
                  onChange={(event) => setSession(event.target.value)}
                />
              </label>
              <label>
                Authorization verdict
                <select
                  value={verdict}
                  onChange={(event) => setVerdict(event.target.value)}
                >
                  <option value="">All verdicts</option>
                  {["allow", "deny", "approval_required"].map((name) => (
                    <option key={name} value={name}>
                      {human(name)}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                Execution outcome
                <select
                  value={outcome}
                  onChange={(event) => setOutcome(event.target.value)}
                >
                  <option value="">All outcomes</option>
                  {[
                    "attempted",
                    "success",
                    "tool_error",
                    "protocol_error",
                    "timed_out",
                    "cancelled_unknown",
                    "connection_unknown",
                    "stopped_before_send",
                    "recovered_unknown",
                  ].map((name) => (
                    <option key={name} value={name}>
                      {human(name)}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                From (Unix seconds)
                <input
                  type="number"
                  min="0"
                  value={from}
                  onChange={(event) => setFrom(event.target.value)}
                />
              </label>
              <label>
                Through (Unix seconds)
                <input
                  type="number"
                  min="0"
                  value={until}
                  onChange={(event) => setUntil(event.target.value)}
                />
              </label>
            </div>
          </details>
        </form>
        <ResourceState state={receipts}>
          {(data) => (
            <>
              <Activity rows={records(data.receipts)} title="Signed receipts" />
              <Pager
                first={() => setAfter(0)}
                next={numeric(data.next)}
                advance={setAfter}
              />
            </>
          )}
        </ResourceState>
      </Panel>
      <Panel
        title="Current chain"
        className="chain-inspector inspector"
        aside={<Badge value={state.data?.connection} />}
      >
        {connected ? (
          <>
            <Details
              items={[
                [
                  "Chain identity",
                  <Digest key="Chain identity" value={chain.chain} />,
                ],
                ["Sequence", display(head.sequence)],
                [
                  "Head commitment",
                  <Digest key="Head commitment" value={head.commitment} />,
                ],
                [
                  "Signing key",
                  <Digest key="Signing key" value={object(chain.key).key_id} />,
                ],
                ["Activation", human(object(chain.activation).activation)],
                ["Trace capture", human(chain.capture)],
              ]}
            />
            <Notice>
              The live head is an operational observation. Independently retain
              a checkpoint to establish later coverage.
            </Notice>
            <div className="panel-actions">
              <a className="button secondary" href="/api/v1/evidence/key">
                Export public key
              </a>
              <a
                className="button secondary"
                href="/api/v1/evidence/checkpoint"
              >
                Export checkpoint
              </a>
              <a className="button secondary" href="/api/v1/evidence/bundle">
                Export evidence bundle
              </a>
            </div>
          </>
        ) : (
          <Notice kind="pending">
            Live evidence is unavailable. Independent verification can use
            imported artifacts.
          </Notice>
        )}
      </Panel>
    </Page>
  );
}

function ReceiptDetail({
  sequence,
  epoch,
}: {
  sequence: string;
  epoch: number;
}) {
  const receipt = useResource(
    `/evidence/receipts/${encodeURIComponent(sequence)}`,
    epoch,
  );
  return (
    <Page
      eyebrow="Evidence / Receipt"
      title={`Receipt ${sequence}`}
      layout="receipt-workspace"
      description="Inspect the signed event and its chain links."
      actions={<Link href="/evidence">Back to evidence</Link>}
    >
      <ResourceState state={receipt}>
        {(data) => {
          const body = object(data.body);
          const event = object(data.event);
          const request = object(event.request);
          const context = object(body.context);
          return (
            <>
              <Panel
                title="Receipt envelope"
                className="inspector"
                aside={<Badge value={event.kind} />}
              >
                <Details
                  items={[
                    ["Format version", display(body.version)],
                    ["Sequence", display(body.sequence)],
                    ["Recorded", time(body.at)],
                    [
                      "Session",
                      <Link
                        key="Session"
                        href={`/sessions/${text(context.session)}`}
                      >
                        {text(context.session)}
                      </Link>,
                    ],
                    ["Chain", <Digest key="Chain" value={body.chain} />],
                    [
                      "Previous link",
                      <Digest key="Previous link" value={body.previous} />,
                    ],
                    [
                      "Event commitment",
                      <Digest
                        key="Event commitment"
                        value={body.event_commitment}
                      />,
                    ],
                    [
                      "Signing key",
                      <Digest key="Signing key" value={body.key_id} />,
                    ],
                    [
                      "Signature",
                      <Digest key="Signature" value={data.signature} />,
                    ],
                    [
                      "Request",
                      text(
                        request.id ?? event.request,
                        "No request associated",
                      ),
                    ],
                  ]}
                />
                <Notice>
                  This is a stored signed assertion. Use independent
                  verification to establish trusted provenance and checkpoint
                  coverage.
                </Notice>
              </Panel>
              <Panel title="Signed event payload">
                <Details
                  items={[
                    ["Event", human(event.kind)],
                    ["Recorded", time(body.at)],
                    [
                      "Disposition",
                      <Badge
                        key="disposition"
                        value={
                          event.disposition ??
                          event.state ??
                          event.change ??
                          event.activation
                        }
                      />,
                    ],
                    [
                      "Request",
                      text(
                        request.id ?? event.request,
                        "No request associated",
                      ),
                    ],
                  ]}
                />
                <details className="raw">
                  <summary>Canonical event JSON</summary>
                  <JsonView
                    label="Canonical receipt event payload"
                    value={event}
                  />
                </details>
              </Panel>
            </>
          );
        }}
      </ResourceState>
    </Page>
  );
}

export function ArtifactInputs({
  bundle,
  setBundle,
  keyText,
  setKey,
  checkpoint,
  setCheckpoint,
}: {
  bundle: string;
  setBundle: (value: string) => void;
  keyText: string;
  setKey: (value: string) => void;
  checkpoint: string;
  setCheckpoint: (value: string) => void;
}) {
  return (
    <>
      <Editor
        label="Evidence bundle JSON"
        value={bundle}
        changed={setBundle}
        max={maximum}
        rows={5}
      />
      <div className="columns">
        <Editor
          label="Trusted public key JSON"
          value={keyText}
          changed={setKey}
          max={4096}
          rows={4}
        />
        <Editor
          label="Trusted checkpoint JSON (optional)"
          value={checkpoint}
          changed={setCheckpoint}
          max={4096}
          rows={4}
        />
      </div>
    </>
  );
}

function VerifyEvidence({ session }: WorkspaceProps) {
  const [bundle, setBundle] = useState("");
  const [keyText, setKey] = useState("");
  const [checkpoint, setCheckpoint] = useState("");
  const controller = useJob(session);
  const result =
    controller.job?.status === "completed"
      ? object(controller.job.result)
      : undefined;
  function submit(event: FormEvent) {
    event.preventDefault();
    controller.run({
      kind: "verify_evidence",
      bundle,
      key: keyText,
      checkpoint: checkpoint.trim() ? checkpoint : null,
    });
  }
  return (
    <Page
      eyebrow="Evidence / Independent verification"
      title="Verify evidence"
      layout="offline-workspace"
      description="Supply the trusted key separately from the bundle. A retained checkpoint establishes coverage through its own sequence."
      actions={<Link href="/evidence">Back to evidence</Link>}
    >
      <Panel title="Verification inputs">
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
          <div className="actions">
            <button
              className="button"
              type="submit"
              disabled={
                !bundle.trim() ||
                !keyText.trim() ||
                controller.pending ||
                controller.submitting
              }
            >
              Verify bundle
            </button>
          </div>
          <JobState controller={controller} />
        </form>
      </Panel>
      {result && <EvidenceResult result={result} />}
    </Page>
  );
}

export function EvidenceResult({ result }: { result: RecordData }) {
  const coverage = text(result.coverage);
  return (
    <Panel title="Verification result" aside={<Badge value={coverage} />}>
      {result.error ? (
        <Notice kind="error">
          {text(result.message, "Evidence verification failed.")}
        </Notice>
      ) : (
        <>
          <Details
            items={[
              ["Coverage", human(coverage)],
              ["Receipt count", display(result.receipt_count)],
              ["First sequence", display(result.first)],
              ["Head sequence", display(object(result.head).sequence)],
              [
                "Head commitment",
                <Digest
                  key="Head commitment"
                  value={object(result.head).commitment}
                />,
              ],
              ["Signatures valid", display(result.signatures_valid)],
              ["Continuity", display(result.chain_continuous)],
              ["Trusted key", display(result.trusted_key)],
            ]}
          />
          <Notice
            kind={
              coverage.includes("unanchored") || coverage.includes("incomplete")
                ? "pending"
                : "plain"
            }
          >
            {text(result.completeness_limit)}
          </Notice>
        </>
      )}
    </Panel>
  );
}
