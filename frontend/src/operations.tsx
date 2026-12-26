import type { AppearancePreferences } from "./appearance";
import { type FormEvent, type ReactNode, useId, useState } from "react";
import {
  api,
  display,
  formatted,
  human,
  numeric,
  object,
  type Operator,
  type RecordData,
  records,
  text,
  time,
  useResource,
} from "./api";
import {
  Badge,
  Confirmation,
  Details,
  Digest,
  EvidenceLink,
  JsonView,
  Link,
  Notice,
  Page,
  Panel,
  RecordTime,
  Table,
} from "./ui";

export type WorkspaceProps = {
  path: string;
  epoch: number;
  session: Operator;
  changed: () => void;
};
type Resource = ReturnType<typeof useResource>;

export function ResourceState({
  state,
  children,
}: {
  state: Resource;
  children: (data: RecordData) => ReactNode;
}) {
  if (!state.data)
    return state.error ? (
      <Notice kind="error">{state.error}</Notice>
    ) : (
      <Notice>Loading committed state…</Notice>
    );
  return (
    <>
      {state.error && <Notice kind="pending">Stale data. {state.error}</Notice>}
      {children(state.data)}
    </>
  );
}

function ident(row: RecordData) {
  return text(row.id);
}
function seq(row: RecordData) {
  return display(object(row.body).sequence);
}

export function Activity({
  rows,
  title = "Security activity",
}: {
  rows: RecordData[];
  title?: string;
}) {
  return (
    <Table
      name={title}
      rows={rows}
      identity={seq}
      columns={[
        {
          heading: "Receipt",
          render: (row) => (
            <EvidenceLink sequence={object(row.body).sequence} />
          ),
        },
        {
          heading: "Event",
          render: (row) => {
            const event = object(row.event);
            const request = object(event.request);
            return (
              <>
                <strong className="sentence">{human(event.kind)}</strong>
                <small>{text(request.tool, "")}</small>
              </>
            );
          },
        },
        {
          heading: "Decision / outcome",
          render: (row) => {
            const event = object(row.event);
            return (
              <Badge
                value={
                  event.disposition ??
                  event.state ??
                  event.change ??
                  event.activation
                }
              />
            );
          },
        },
        {
          heading: "Session",
          render: (row) => (
            <span className="mono">
              {text(object(object(row.body).context).session)}
            </span>
          ),
        },
        {
          heading: "Recorded",
          render: (row) => (
            <span className="small">{time(object(row.body).at)}</span>
          ),
        },
      ]}
    />
  );
}

export function Overview({
  runtime,
  epoch,
  refresh,
}: {
  runtime: RecordData | undefined;
  epoch: number;
  refresh: () => void;
}) {
  const latest = object(runtime?.latest);
  const operational = object(latest.operations);
  const observations = object(operational.observations);
  const counters = object(observations.counters);
  const recent = records(observations.recent).map((row, index) => ({
    category: row.category,
    uptime_seconds: row.uptime_seconds,
    index,
  }));
  const session = object(latest.session);
  const evidence = object(latest.evidence);
  const head = numeric(object(evidence.head).sequence);
  const activity = useResource(
    head === undefined
      ? null
      : `/evidence/receipts?after=${Math.max(0, head - 8)}`,
    epoch,
  );
  const used = numeric(session.consumed);
  const budget = numeric(session.budget);
  return (
    <Page
      eyebrow="Runtime operations"
      title="Overview"
      description="Gateway status, pending authority reviews and recent committed activity."
      layout="overview-workspace"
      actions={
        <button type="button" className="button secondary" onClick={refresh}>
          Refresh
        </button>
      }
    >
      {!runtime ? (
        <Notice>Connecting to the gateway…</Notice>
      ) : runtime.connection !== "connected" ? (
        <Notice kind="pending">
          Gateway disconnected. Check the terminal running your local gateway.
          Live values are unavailable.{" "}
          <Link href="/evidence/verify">Verify saved evidence</Link> or{" "}
          <Link href="/replay">open offline replay</Link>.
        </Notice>
      ) : (
        <>
          <div className="runtime-brief">
            <div className="runtime-current">
              <span className="muted">Gateway</span>
              <Badge value={runtime.connection} />
              <Link
                href={`/sessions/${text(session.session, "")}`}
                className="mono"
              >
                {text(session.session)}
              </Link>
            </div>
            <Details
              items={[
                [
                  "Reservations",
                  used !== undefined && budget !== undefined
                    ? `${used} / ${budget}`
                    : "Unavailable",
                ],
                [
                  "Pending approvals",
                  <Link key="approval" href="/approvals">
                    {display(session.pending)} pending
                  </Link>,
                ],
                [
                  "Evidence head",
                  <Link key="head" href="/evidence" className="mono">
                    {head === undefined ? "Unavailable" : `#${head}`}
                  </Link>,
                ],
              ]}
            />
          </div>
          <Panel
            title="Recent committed activity"
            className="overview-activity"
            aside={<Link href="/evidence">All receipts</Link>}
          >
            {head === undefined ? (
              <Notice>
                There are no signed receipts available for this session.
              </Notice>
            ) : (
              <ResourceState state={activity}>
                {(data) => <Activity rows={records(data.receipts).reverse()} />}
              </ResourceState>
            )}
          </Panel>
          <div className="columns">
            <Panel
              title="Runtime health"
              aside={<Badge value={runtime.connection} />}
            >
              <Details
                items={[
                  [
                    "Durable storage",
                    <Badge
                      key="Durable storage"
                      value={object(latest.storage).status}
                    />,
                  ],
                  [
                    "Protocol",
                    <code key="Protocol">MCP {text(runtime.protocol)}</code>,
                  ],
                  [
                    "Version",
                    <code key="Version">{text(runtime.version)}</code>,
                  ],
                  [
                    "Configured upstreams",
                    Array.isArray(runtime.configured_upstreams)
                      ? runtime.configured_upstreams
                          .map((entry) => text(entry))
                          .join(", ")
                      : "Unavailable",
                  ],
                  [
                    "Dispatch mode",
                    latest.dispatch_quarantined === true
                      ? "Quarantined"
                      : "Gateway-managed",
                  ],
                  [
                    "Gateway readiness",
                    <Badge key="readiness" value={operational.readiness} />,
                  ],
                  [
                    "Gateway uptime (seconds)",
                    display(operational.uptime_seconds),
                  ],
                  ["Gateway ingress", human(object(latest.deployment).ingress)],
                  [
                    "Configured stdio upstreams",
                    display(
                      object(latest.deployment).configured_stdio_upstreams,
                    ),
                  ],
                  [
                    "Configured HTTP upstreams",
                    display(
                      object(latest.deployment).configured_http_upstreams,
                    ),
                  ],
                  ["Last successful observation", time(latest.observed_at)],
                ]}
              />
              <Table
                name="Last observed upstream state"
                rows={records(latest.upstreams)}
                identity={(row) => text(row.server)}
                columns={[
                  {
                    heading: "Upstream",
                    render: (row) => <code>{text(row.server)}</code>,
                  },
                  {
                    heading: "Transport",
                    render: (row) => human(row.transport),
                  },
                  {
                    heading: "Last observed",
                    render: (row) => human(row.last_observed),
                  },
                  { heading: "At", render: (row) => time(row.observed_at) },
                ]}
              />
            </Panel>
            <Panel title="Authorization posture">
              <Details
                items={[
                  [
                    "Active contexts",
                    display(object(latest.context_counts).active_sessions),
                  ],
                  [
                    "Active context workflows",
                    display(object(latest.context_counts).active_workflows),
                  ],
                  [
                    "Unexpired context approval requests",
                    display(
                      object(latest.context_counts).unexpired_pending_requests,
                    ),
                  ],
                  ["Observed successes", display(latest.observed_success)],
                  ["Rejected ledger records", display(latest.rejected_records)],
                  ["Unknown outcomes", display(session.unknown)],
                  [
                    "Confidentiality",
                    <Badge
                      key="Confidentiality"
                      value={session.confidentiality}
                    />,
                  ],
                  [
                    "Contract",
                    <Digest key="Contract" value={session.contract} />,
                  ],
                ]}
              />
              {used !== undefined && budget !== undefined && budget > 0 && (
                <div className="budget">
                  <span>Reservation capacity</span>
                  <progress
                    value={used}
                    max={budget}
                    aria-label="Reservation capacity"
                  />
                </div>
              )}
            </Panel>
          </div>
          {operational.source === "process_local" && (
            <Panel title="Gateway observations since startup">
              <Details
                items={[
                  [
                    "Dispatch attempts",
                    display(counters.dispatch_attempted ?? 0),
                  ],
                  [
                    "Approval requirements observed",
                    display(counters.approval_required ?? 0),
                  ],
                  [
                    "Policy or authority denials observed",
                    display(counters.authorization_denied ?? 0),
                  ],
                  [
                    "Budget limits observed",
                    display(counters.budget_exhausted ?? 0),
                  ],
                  [
                    "Ambiguous outcomes observed",
                    display(counters.ambiguous_outcome ?? 0),
                  ],
                ]}
              />
              {(numeric(counters.ambiguous_outcome) ?? 0) > 0 && (
                <Notice kind="pending">
                  An attempt may have taken effect. Inspect the committed
                  execution history and reconcile the upstream effect before
                  deciding how to proceed.
                </Notice>
              )}
              <Table
                name="Recent process observations"
                rows={recent.reverse()}
                identity={(row) => display(row.index)}
                columns={[
                  {
                    heading: "Observation",
                    render: (row) => human(row.category),
                  },
                  {
                    heading: "Seconds after startup",
                    render: (row) => display(row.uptime_seconds),
                  },
                ]}
              />
            </Panel>
          )}
        </>
      )}
    </Page>
  );
}

export function Sessions({ path, epoch, session, changed }: WorkspaceProps) {
  const id = path.split("/")[2];
  const request = path.split("/")[4];
  const [term, setTerm] = useState<number>();
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState("");
  const [after, setAfter] = useState(0);
  const state = useResource(
    id ? `/sessions/${encodeURIComponent(id)}` : "/sessions",
    epoch,
  );
  const events = useResource(
    id && !request ? `/evidence/receipts?after=${after}` : null,
    epoch,
  );
  const requests = useResource(id && !request ? "/requests" : null, epoch);
  const detail = useResource(
    request ? `/requests/${encodeURIComponent(request)}` : null,
    epoch,
  );
  if (id && request)
    return (
      <Page
        eyebrow="Live sessions / Request"
        title="Request detail"
        actions={<Link href={`/sessions/${id}`}>Back to session</Link>}
      >
        <ResourceState state={detail}>
          {(data) => <RequestView data={data} />}
        </ResourceState>
      </Page>
    );
  if (!id)
    return (
      <Page
        eyebrow="Runtime operations"
        title="Live Sessions"
        description="Inspect the authorization session owned by the configured gateway, including its terminal history."
      >
        <Panel title="Authorization sessions" className="indexed-list">
          <div className="filters">
            <label>
              Search sessions
              <input
                value={search}
                onChange={(event) => setSearch(event.target.value)}
              />
            </label>
            <label>
              Status
              <select
                value={filter}
                onChange={(event) => setFilter(event.target.value)}
              >
                <option value="">All states</option>
                <option>active</option>
                <option>terminated</option>
                <option>expired</option>
              </select>
            </label>
          </div>
          <ResourceState state={state}>
            {(data) => (
              <Table
                name="Authorization sessions"
                rows={records(data.entries).filter(
                  (row) =>
                    text(row.session)
                      .toLowerCase()
                      .includes(search.trim().toLowerCase()) &&
                    (!filter || filter === row.status),
                )}
                identity={(row) => text(row.session)}
                columns={[
                  {
                    heading: "Session",
                    render: (row) => (
                      <Link
                        href={`/sessions/${text(row.session)}`}
                        className="mono"
                      >
                        {text(row.session)}
                      </Link>
                    ),
                  },
                  {
                    heading: "Status",
                    render: (row) => <Badge value={row.status} />,
                  },
                  {
                    heading: "Contract",
                    render: (row) => <Digest value={row.contract} />,
                  },
                  {
                    heading: "Budget",
                    render: (row) =>
                      `${display(row.consumed)} / ${display(row.budget)}`,
                  },
                  {
                    heading: "Confidentiality",
                    render: (row) => <Badge value={row.confidentiality} />,
                  },
                  { heading: "Expires", render: (row) => time(row.expires_at) },
                ]}
              />
            )}
          </ResourceState>
        </Panel>
      </Page>
    );
  return (
    <Page
      eyebrow="Live sessions / Detail"
      title={id}
      layout="record-workspace"
      actions={<Link href="/sessions">All sessions</Link>}
    >
      <div className="session-rails">
        <Panel
          title="Signed timeline"
          aside={<Link href="/evidence">Open evidence</Link>}
        >
          <ResourceState state={events}>
            {(data) => (
              <>
                <Activity rows={records(data.receipts)} />
                <Pager
                  first={() => setAfter(0)}
                  next={numeric(data.next)}
                  advance={setAfter}
                />
              </>
            )}
          </ResourceState>
        </Panel>
        <Panel title="Persistent request ledger">
          <ResourceState state={requests}>
            {(data) => (
              <Table
                name="Persistent request ledger"
                rows={records(data.entries)}
                identity={ident}
                columns={[
                  {
                    heading: "Request",
                    render: (row) => (
                      <Link
                        className="mono"
                        href={`/sessions/${id}/requests/${ident(row)}`}
                      >
                        {ident(row)}
                      </Link>
                    ),
                  },
                  {
                    heading: "State",
                    render: (row) => <Badge value={row.phase} />,
                  },
                  { heading: "Reason", render: (row) => human(row.reason) },
                  {
                    heading: "Updated",
                    render: (row) => <RecordTime row={row} />,
                  },
                ]}
              />
            )}
          </ResourceState>
        </Panel>
      </div>
      <ResourceState state={state}>
        {(data) => {
          const info = object(data.session);
          return (
            <>
              <Panel
                title="Security context"
                className="inspector"
                aside={<Badge value={info.status} />}
              >
                <Details
                  items={[
                    [
                      "Contract",
                      <Digest key="Contract" value={info.contract} />,
                    ],
                    [
                      "Configuration",
                      <Digest key="Configuration" value={info.configuration} />,
                    ],
                    ["Revision", display(info.revision)],
                    [
                      "Budget used",
                      `${display(info.consumed)} / ${display(info.budget)}`,
                    ],
                    [
                      "Confidentiality",
                      <Badge
                        key="Confidentiality"
                        value={info.confidentiality}
                      />,
                    ],
                    ["Created", time(info.created_at)],
                    ["Expires", time(info.expires_at)],
                  ]}
                />
                {Boolean(info.workflow) && (
                  <p>
                    <Link href="/workflow">Manage workflow lifecycle</Link>
                  </p>
                )}
                {info.status === "active" && !info.workflow && !state.error && (
                  <div className="panel-actions">
                    <button
                      className="button danger"
                      type="button"
                      onClick={() => setTerm(numeric(info.revision))}
                    >
                      Terminate session
                    </button>
                  </div>
                )}
              </Panel>
              {term !== undefined && (
                <Confirmation
                  title="Terminate session"
                  expected={`TERMINATE ${id}`}
                  close={() => setTerm(undefined)}
                  summary={
                    <p>
                      This stops new authorizations for {id}. Existing upstream
                      effects remain.
                    </p>
                  }
                  confirm={async (confirmation) => {
                    await api(`/sessions/${id}/terminate`, {
                      body: { confirmation, revision: term },
                      csrf: session.csrf,
                    });
                    changed();
                  }}
                />
              )}
            </>
          );
        }}
      </ResourceState>
    </Page>
  );
}

export function Pager({
  first,
  next,
  advance,
}: {
  first: () => void;
  next: number | undefined;
  advance: (next: number) => void;
}) {
  return (
    <div className="pagination">
      <button type="button" className="text-button" onClick={first}>
        First page
      </button>
      <button
        type="button"
        className="button secondary"
        disabled={next === undefined}
        onClick={() => {
          if (next !== undefined) advance(next);
        }}
      >
        Next page
      </button>
    </div>
  );
}

function RequestView({ data }: { data: RecordData }) {
  const binding = object(data.binding);
  const selector = object(binding.selector);
  return (
    <Panel title="Bound request" aside={<Badge value={data.phase} />}>
      <Details
        items={[
          ["Request", <code key="Request">{ident(data)}</code>],
          [
            "Session",
            <Link key="Session" href={`/sessions/${text(data.session)}`}>
              {text(data.session)}
            </Link>,
          ],
          ["Server", text(selector.server)],
          ["Tool", text(selector.tool)],
          ["Action", text(selector.action)],
          ["Resource", <code key="Resource">{text(selector.resource)}</code>],
          ["Contract", <Digest key="Contract" value={data.contract} />],
          [
            "Configuration",
            <Digest key="Configuration" value={data.configuration} />,
          ],
          [
            "Request commitment",
            <Digest key="Request commitment" value={data.digest} />,
          ],
          [
            "Schema fingerprint",
            <Digest key="Schema fingerprint" value={data.fingerprint} />,
          ],
          [
            "Classification",
            <Badge
              key="Classification"
              value={object(data.flow).classification}
            />,
          ],
          ["Recorded reason", human(data.reason)],
          ["Reservation revision", display(data.revision)],
          [
            "Approval state",
            <Badge key="Approval state" value={data.approval} />,
          ],
          [
            "Signed evidence",
            <Link
              key="Signed evidence"
              href={`/evidence?request=${encodeURIComponent(ident(data))}`}
            >
              Find request receipts
            </Link>,
          ],
        ]}
      />
    </Panel>
  );
}

export function Approvals({ path, epoch, session, changed }: WorkspaceProps) {
  const id = path.split("/")[2];
  const [filter, setFilter] = useState("");
  const [offset, setOffset] = useState(0);
  const [review, setReview] = useState<{
    action: "approve" | "deny" | "revoke";
    data: RecordData;
  }>();
  const action = review?.action;
  const state = useResource(
    id
      ? `/approvals/${encodeURIComponent(id)}`
      : `/approvals?offset=${offset}${filter ? `&status=${filter}` : ""}`,
    epoch,
  );
  if (!id)
    return (
      <Page
        eyebrow="Runtime operations"
        title="Approvals"
        description="Review exact, time-bound operations before granting one use of authority."
      >
        <Panel title="Approval inbox" className="inbox-panel">
          <div className="filters">
            <label>
              Approval state
              <select
                value={filter}
                onChange={(event) => {
                  setFilter(event.target.value);
                  setOffset(0);
                }}
              >
                <option value="">All states</option>
                {[
                  "pending",
                  "approved",
                  "consumed",
                  "denied",
                  "revoked",
                  "expired",
                ].map((status) => (
                  <option key={status}>{status}</option>
                ))}
              </select>
            </label>
          </div>
          <ResourceState state={state}>
            {(data) => (
              <>
                <Table
                  name="Approval inbox"
                  empty={
                    filter
                      ? "No approvals match this filter."
                      : "No approval requests yet. Requests that require review appear here."
                  }
                  rows={records(data.entries)}
                  identity={ident}
                  columns={[
                    {
                      heading: "Challenge",
                      render: (row) => (
                        <Link
                          href={`/approvals/${ident(row)}`}
                          className="mono"
                        >
                          {ident(row)}
                        </Link>
                      ),
                    },
                    {
                      heading: "Operation",
                      render: (row) =>
                        text(object(object(row.binding).selector).tool),
                    },
                    {
                      heading: "Resource",
                      render: (row) => (
                        <code>
                          {text(object(object(row.binding).selector).resource)}
                        </code>
                      ),
                    },
                    {
                      heading: "State",
                      render: (row) => <Badge value={row.approval} />,
                    },
                    {
                      heading: "Expires",
                      render: (row) => time(row.approval_expires),
                    },
                  ]}
                />
                <Pager
                  first={() => setOffset(0)}
                  next={numeric(data.next_offset)}
                  advance={setOffset}
                />
              </>
            )}
          </ResourceState>
        </Panel>
      </Page>
    );
  return (
    <Page
      eyebrow="Approvals / Review"
      layout="approval-workspace"
      title="Review approval"
      description="Inspect the exact request binding and its current eligibility."
      actions={<Link href="/approvals">Back to approvals</Link>}
    >
      <ResourceState state={state}>
        {(data) => (
          <>
            <div className="approval-strip">
              <div>
                <span className="kicker">Challenge</span>
                <strong className="mono">{id}</strong>
              </div>
              <Badge value={data.approval} />
            </div>
            <RequestView data={data} />
            <div className="approval-inspector">
              <Panel title="Operator decision" className="inspector">
                <Details
                  items={[
                    ["Applicable rule", human(data.approval_rule)],
                    ["Expires", time(data.approval_expires)],
                    [
                      "Argument names",
                      Array.isArray(data.argument_names)
                        ? data.argument_names
                            .map((name) => text(name))
                            .join(", ")
                        : "Unavailable",
                    ],
                  ]}
                />
                <Notice>
                  Raw argument values are omitted. Approval authorizes one exact
                  resubmission. It does not send a request upstream.
                </Notice>
                {!state.error && (
                  <div className="panel-actions">
                    {data.approval === "pending" && (
                      <>
                        <button
                          type="button"
                          className="button"
                          onClick={() => setReview({ action: "approve", data })}
                        >
                          Approve request
                        </button>
                        <button
                          type="button"
                          className="button danger"
                          onClick={() => setReview({ action: "deny", data })}
                        >
                          Deny request
                        </button>
                      </>
                    )}
                    {data.approval === "approved" && (
                      <button
                        type="button"
                        className="button danger"
                        onClick={() => setReview({ action: "revoke", data })}
                      >
                        Revoke approval
                      </button>
                    )}
                  </div>
                )}
              </Panel>
              <Panel title="Approval history" className="inspector">
                <Table
                  name="Approval history"
                  rows={records(data.events)}
                  identity={(row) => text(row.state)}
                  columns={[
                    {
                      heading: "Transition",
                      render: (row) => <Badge value={row.state} />,
                    },
                    { heading: "Actor", render: (row) => text(row.actor) },
                    { heading: "At", render: (row) => time(row.at) },
                  ]}
                />
              </Panel>
            </div>
            {review && action && (
              <Confirmation
                title={`${action.slice(0, 1).toUpperCase()}${action.slice(1)} request`}
                expected={`${action.toUpperCase()} ${id}`}
                close={() => setReview(undefined)}
                summary={
                  <p>
                    Review{" "}
                    <code>
                      {text(
                        object(object(review.data.binding).selector).resource,
                      )}
                    </code>{" "}
                    with commitment <Digest value={review.data.digest} /> before
                    submitting.
                  </p>
                }
                confirm={async (confirmation) => {
                  await api(`/approvals/${id}/review`, {
                    body: {
                      action,
                      confirmation,
                      digest: review.data.digest,
                      revision: review.data.session_revision,
                    },
                    csrf: session.csrf,
                  });
                  changed();
                }}
              />
            )}
          </>
        )}
      </ResourceState>
    </Page>
  );
}

export async function importText(
  file: File | undefined,
  max: number,
  apply: (value: string) => void,
) {
  if (!file) return;
  if (file.size > max)
    throw new Error("The selected file exceeds the supported size.");
  apply(await file.text());
}

export function Editor({
  label,
  value,
  changed,
  max = 65536,
  rows = 8,
}: {
  label: string;
  value: string;
  changed: (value: string) => void;
  max?: number;
  rows?: number;
}) {
  const [error, setError] = useState("");
  const id = useId();
  return (
    <div className="editor">
      <label htmlFor={id}>{label}</label>
      <textarea
        id={id}
        value={value}
        onChange={(event) => changed(event.target.value)}
        rows={rows}
        maxLength={max}
        spellCheck={false}
      />
      <label className="file-input">
        Import {label.toLowerCase()}
        <input
          type="file"
          onChange={(event) => {
            setError("");
            importText(event.target.files?.[0], max, changed).catch(
              (error: unknown) =>
                setError(
                  error instanceof Error
                    ? error.message
                    : "File import failed.",
                ),
            );
          }}
        />
      </label>
      {error && <Notice kind="error">{error}</Notice>}
    </div>
  );
}

export function Contracts({ path, epoch, session }: WorkspaceProps) {
  const active = useResource("/contracts/active", epoch);
  const [source, setSource] = useState("");
  const [result, setResult] = useState<RecordData>();
  const [comparison, setComparison] = useState<RecordData>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const validate = path.endsWith("/validate");
  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError("");
    setResult(undefined);
    setComparison(undefined);
    try {
      setResult(
        await api("/contracts/validate", {
          body: { source },
          csrf: session.csrf,
        }),
      );
    } catch (error) {
      setError(error instanceof Error ? error.message : "Validation failed.");
    } finally {
      setBusy(false);
    }
  }
  return (
    <Page
      eyebrow="Policy"
      title={validate ? "Validate contract" : "Contracts"}
      description={
        validate
          ? "Compile and compare a YAML draft. Validation leaves the live contract unchanged."
          : "Read the rules and original YAML bound to the current session."
      }
      layout={validate ? "policy-draft" : "policy-workspace"}
      actions={
        <>
          <Link href="/contracts/inspect">Active contract</Link>
          <Link href="/contracts/validate" className="button secondary">
            Validate contract
          </Link>
        </>
      }
    >
      {validate ? (
        <>
          <Panel title="Proposed YAML" className="editor-pane">
            <form className="form-stack" onSubmit={submit}>
              <Editor
                label="Contract source"
                value={source}
                changed={setSource}
              />
              <div className="actions">
                <button
                  type="submit"
                  className="button"
                  disabled={!source.trim() || busy}
                >
                  {busy ? "Validating…" : "Validate draft"}
                </button>
                <button
                  type="button"
                  className="button secondary"
                  disabled={!source.trim() || !active.data?.source}
                  onClick={async () => {
                    setError("");
                    try {
                      setComparison(
                        await api("/contracts/compare", {
                          body: {
                            original: active.data?.source,
                            alternative: source,
                          },
                          csrf: session.csrf,
                        }),
                      );
                    } catch (error) {
                      setError(
                        error instanceof Error
                          ? error.message
                          : "Comparison failed.",
                      );
                    }
                  }}
                >
                  Compare with active
                </button>
              </div>
              {error && <Notice kind="error">{error}</Notice>}
            </form>
          </Panel>
          {result && (
            <Panel
              title="Compiler result"
              aside={
                <Badge value={result.valid === true ? "valid" : "invalid"} />
              }
            >
              {result.valid === true ? (
                <ContractDetails data={result} />
              ) : (
                <div className="panel-body">
                  <Notice kind="error">
                    {text(
                      object(result.diagnostic).message,
                      "The contract was rejected.",
                    )}
                  </Notice>
                  <JsonView value={result.diagnostic} />
                </div>
              )}
            </Panel>
          )}
          {comparison && (
            <Panel title="Structural comparison">
              <div className="panel-body">
                <Notice>
                  Structural changes describe compiled fields. Replay Lab
                  evaluates behavioral differences.
                </Notice>
                <ContractDiff
                  original={object(comparison.original)}
                  alternative={object(comparison.alternative)}
                />
                <Link href="/replay">Open Replay Lab</Link>
              </div>
            </Panel>
          )}
        </>
      ) : (
        <ResourceState state={active}>
          {(data) => (
            <>
              <Panel
                title="Active contract"
                aside={<span className="badge good">Bound to session</span>}
              >
                <ContractDetails data={data} />
              </Panel>
              <Panel
                title="Original YAML source"
                className="editor-pane"
                aside={<Digest value={data.digest} />}
              >
                <JsonSource source={text(data.source)} />
              </Panel>
            </>
          )}
        </ResourceState>
      )}
    </Page>
  );
}

function JsonSource({ source }: { source: string }) {
  return (
    <section aria-label="Original YAML source">
      <pre className="code yaml">
        {Array.from(source.matchAll(/^[^\n]*/gm), (match) => {
          const line = match[0];
          const split = line.indexOf(":");
          return (
            <span className="source-line" key={`${match.index}-${line}`}>
              {line.trimStart().startsWith("#") ? (
                <span className="muted">{line}</span>
              ) : split >= 0 ? (
                <>
                  <span className="syntax">{line.slice(0, split)}</span>
                  {line.slice(split)}
                </>
              ) : (
                line
              )}
              {"\n"}
            </span>
          );
        })}
      </pre>
    </section>
  );
}

function ContractDetails({ data }: { data: RecordData }) {
  const compiled = object(data.compiled);
  const rules: RecordData[] = ["permissions", "denials", "approvals"].flatMap(
    (name) =>
      records(compiled[name]).map((rule) => ({ ...rule, effect: name })),
  );
  return (
    <>
      <Details
        items={[
          ["Contract", text(compiled.id)],
          ["Version", text(compiled.api_version)],
          ["Revision", display(compiled.revision)],
          ["Digest", <Digest key="Digest" value={data.digest} />],
          [
            "Matching",
            "Exact selectors. Explicit deny takes precedence. Default deny.",
          ],
          ["Dispatch budget", display(object(compiled.session).max_dispatches)],
          ["Rules", display(rules.length)],
        ]}
      />
      <Table
        name="Compiled rules"
        rows={rules}
        identity={(row) => formatted(row)}
        columns={[
          { heading: "Effect", render: (row) => <Badge value={row.effect} /> },
          { heading: "Server", render: (row) => text(row.server) },
          { heading: "Tool", render: (row) => <code>{text(row.tool)}</code> },
          { heading: "Action", render: (row) => text(row.action) },
          {
            heading: "Resource",
            render: (row) => <code>{text(row.resource)}</code>,
          },
        ]}
      />
      <details className="raw">
        <summary>Compiled constraints and confidentiality</summary>
        <JsonView
          value={{
            session: compiled.session,
            information_flow: compiled.information_flow,
          }}
        />
      </details>
    </>
  );
}

function ContractDiff({
  original,
  alternative,
}: {
  original: RecordData;
  alternative: RecordData;
}) {
  if (original.valid !== true || alternative.valid !== true)
    return (
      <Notice kind="error">Both drafts must compile for comparison.</Notice>
    );
  const before = object(original.compiled);
  const after = object(alternative.compiled);
  const changes = Array.from(
    new Set([...Object.keys(before), ...Object.keys(after)]),
  ).filter((key) => formatted(before[key]) !== formatted(after[key]));
  return changes.length === 0 ? (
    <Notice>No structural changes.</Notice>
  ) : (
    <>
      <Details
        items={[
          [
            "Original digest",
            <Digest key="Original digest" value={original.digest} />,
          ],
          [
            "Alternative digest",
            <Digest key="Alternative digest" value={alternative.digest} />,
          ],
        ]}
      />
      {changes.map((key) => (
        <details key={key} className="raw">
          <summary>{human(key)}</summary>
          <div className="columns">
            <JsonView value={before[key]} label="Original" />
            <JsonView value={after[key]} label="Alternative" />
          </div>
        </details>
      ))}
    </>
  );
}

export function Settings({
  epoch,
  expires,
  compact,
  changeSidebar,
  appearance,
  setAppearance,
}: WorkspaceProps &
  AppearancePreferences & {
    expires: string;
    compact: boolean;
    changeSidebar: (value: boolean) => void;
  }) {
  const state = useResource("/settings", epoch);
  const [copyStatus, setCopyStatus] = useState("");
  return (
    <Page
      eyebrow="Local workstation"
      title="Settings"
      description="Inspect your operator session, evidence trust, and supported runtime capabilities."
    >
      <Panel title="Appearance" className="preferences">
        <fieldset className="appearance-options">
          <legend>Color appearance</legend>
          {(["dark", "light", "system"] as const).map((choice) => (
            <label key={choice} className={`appearance-choice ${choice}`}>
              <input
                type="radio"
                name="appearance"
                value={choice}
                checked={appearance === choice}
                onChange={() => setAppearance(choice)}
              />
              <span className="appearance-swatch" aria-hidden="true">
                <span />
              </span>
              <span className="sentence">{choice}</span>
            </label>
          ))}
        </fieldset>
        <div className="panel-actions">
          <label className="inline-control">
            <input
              type="checkbox"
              checked={compact}
              onChange={(event) => changeSidebar(event.target.checked)}
            />
            Use compact sidebar
          </label>
        </div>
      </Panel>
      <ResourceState state={state}>
        {(data) => {
          const runtime = object(data.runtime);
          const latest = object(runtime.latest);
          const evidence = object(latest.evidence);
          return (
            <div className="columns">
              <Panel title="Operator session">
                <Details
                  items={[
                    [
                      "Connection",
                      <Badge key="Connection" value={runtime.connection} />,
                    ],
                    ["Endpoint", text(data.origin)],
                    ["Expires", expires],
                    ["Transport", human(data.transport)],
                  ]}
                />
              </Panel>
              <Panel title="Runtime and storage">
                <Details
                  items={[
                    ["Version", text(data.version)],
                    ["Protocol", text(data.protocol)],
                    ["Storage schema", display(object(latest.storage).schema)],
                    ["Replay capture", human(evidence.capture)],
                  ]}
                />
              </Panel>
              <Panel title="Evidence trust">
                <Details
                  items={[
                    [
                      "Signing key",
                      <Digest
                        key="Signing key"
                        value={object(evidence.key).key_id}
                      />,
                    ],
                    ["Signing-key rotation", "Unsupported in place"],
                  ]}
                />
                <Notice>
                  Retain the public key and signed checkpoints separately from
                  mutable gateway state.
                </Notice>
                {runtime.connection === "connected" && (
                  <div className="panel-actions">
                    <a href="/api/v1/evidence/key" className="button secondary">
                      Export public key
                    </a>
                  </div>
                )}
              </Panel>
              <Panel title="Diagnostics" className="diagnostics-panel">
                <button
                  className="button secondary"
                  type="button"
                  onClick={async () => {
                    try {
                      await navigator.clipboard.writeText(
                        formatted({
                          version: text(data.version),
                          protocol: text(data.protocol),
                          connection: text(runtime.connection),
                          storage_schema: display(
                            object(latest.storage).schema,
                          ),
                          dispatch:
                            typeof latest.dispatch_quarantined === "boolean"
                              ? latest.dispatch_quarantined
                                ? "quarantined"
                                : "gateway-managed"
                              : "unavailable",
                        }),
                      );
                      setCopyStatus("Diagnostic summary copied.");
                    } catch {
                      setCopyStatus("Clipboard unavailable.");
                    }
                  }}
                >
                  Copy diagnostic summary
                </button>
                <p role="status">{copyStatus}</p>
              </Panel>
              <Panel title="Analysis limits">
                <JsonView value={data.analysis} />
                <Notice>
                  Offline analysis only uses explicitly selected artifacts and
                  supported model inputs.
                </Notice>
              </Panel>
            </div>
          );
        }}
      </ResourceState>
    </Page>
  );
}
