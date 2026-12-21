import { useState } from "react";
import {
  api,
  display,
  human,
  numeric,
  object,
  type RecordData,
  text,
  useResource,
} from "./api";
import { ResourceState, type WorkspaceProps } from "./operations";
import {
  Confirmation,
  Details,
  Digest,
  JsonView,
  Link,
  Notice,
  Page,
  Panel,
} from "./ui";

type Change = Record<string, string | boolean | RecordData>;
type ConfirmationRequest = {
  change: Change;
  phrase: string;
  revision: number;
  title: string;
};
const entries = (value: unknown) => Object.entries(object(value));

export function Management({ epoch, session, changed }: WorkspaceProps) {
  const state = useResource("/management", epoch);
  const [source, setSource] = useState("");
  const [before, setBefore] = useState("");
  const [after, setAfter] = useState("");
  const [sourceView, setSourceView] = useState("");
  const [selectedPolicy, setSelectedPolicy] = useState("");
  const [selectedServers, setSelectedServers] = useState<
    Record<string, string>
  >({});
  const [result, setResult] = useState<RecordData>();
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState("");
  const [pending, setPending] = useState<ConfirmationRequest>();

  const run = async (fn: () => Promise<RecordData>) => {
    setBusy(true);
    setFailure("");
    setResult(undefined);
    try {
      setResult(await fn());
    } catch (error) {
      setFailure(
        error instanceof Error ? error.message : "Management request failed.",
      );
    } finally {
      setBusy(false);
      changed();
    }
  };
  const post = (action: string, body: RecordData) =>
    api(`/management/${action}`, { body, csrf: session.csrf });
  const mutate = (revision: number, change: Change, confirmation?: string) =>
    post("change", { revision, change, confirmation });
  return (
    <Page
      eyebrow="Trusted configuration"
      title="Management"
      layout="administration-workspace"
    >
      <ResourceState state={state}>
        {(data) => {
          const registry = object(data.registry);
          const profile = object(registry.profile);
          const current = numeric(registry.revision);
          if (current === undefined)
            return <Notice>Management is unavailable for this gateway.</Notice>;
          const locked = busy || Boolean(state.error);
          const policies = entries(registry.policies);
          const servers = entries(registry.servers);
          const revisions = entries(registry.server_revisions);
          const catalogs = object(data.catalogs);
          const selection = {
            policy: selectedPolicy || text(profile.policy, ""),
            constraints: text(profile.constraints, ""),
            servers: Object.fromEntries(
              servers.flatMap(([id]) => {
                const selected =
                  selectedServers[id] ?? text(object(profile.servers)[id], "");
                return selected ? [[id, selected]] : [];
              }),
            ),
          };
          const confirm = (title: string, phrase: string, change: Change) =>
            setPending({ title, phrase, change, revision: current });
          return (
            <>
              <Panel
                title="Committed configuration"
                className="authority-summary"
              >
                <Details
                  items={[
                    ["Management revision", display(current)],
                    [
                      "Default for future contexts",
                      <Digest key="default" value={registry.default} />,
                    ],
                    [
                      "Bound to this context",
                      <Digest key="bound" value={registry.bound} />,
                    ],
                  ]}
                />
                <p>
                  Activation and rollback select a default for future contexts.
                  This workflow keeps its bound snapshot and accounting.
                </p>
                <div className="panel-actions">
                  <Link href="/workflow">Inspect workflow</Link>
                </div>
              </Panel>
              <Panel title="Trusted servers" className="registry-list">
                {servers.length === 0 && (
                  <Notice>
                    Admit a server revision from the trusted local operator CLI.
                  </Notice>
                )}
                {servers.map(([id, entry]) => {
                  const lifecycle = text(object(entry).status);
                  const catalog = object(catalogs[id]);
                  const observedRevision = text(catalog.revision, "");
                  const health = object(data.health)[id];
                  return (
                    <details key={id}>
                      <summary>
                        {id} · {human(lifecycle)} ·{" "}
                        {human(catalog.status ?? "not_started")}
                      </summary>
                      <p>
                        Protocol {text(catalog.protocol, "unobserved")}. Health
                        snapshot{" "}
                        {Array.isArray(health)
                          ? display(health[1])
                          : "unavailable"}
                        .
                      </p>
                      <ul>
                        {revisions
                          .filter(
                            ([, row]) =>
                              object(object(row).record).server === id,
                          )
                          .map(([digest, row]) => (
                            <li key={digest}>
                              <code>{digest}</code>{" "}
                              {object(row).validated
                                ? "validated"
                                : "registered"}{" "}
                              {object(object(row).record).remote ? (
                                <span>
                                  · Streamable HTTP ·{" "}
                                  {human(
                                    object(object(object(row).record).remote)
                                      .trust,
                                  )}
                                </span>
                              ) : (
                                <span>· Stdio</span>
                              )}
                            </li>
                          ))}
                      </ul>
                      {observedRevision && <JsonView value={catalog} />}
                      <div className="actions">
                        {observedRevision && (
                          <button
                            type="button"
                            className="button secondary"
                            disabled={locked || catalog.status !== "ready"}
                            onClick={() =>
                              void run(() =>
                                post("validate-server", {
                                  revision: current,
                                  digest: observedRevision,
                                }),
                              )
                            }
                          >
                            Validate {id}
                          </button>
                        )}
                        {lifecycle !== "retired" && (
                          <>
                            <button
                              type="button"
                              className="button secondary"
                              disabled={locked}
                              onClick={() => {
                                const enable = lifecycle !== "enabled";
                                confirm(
                                  enable ? "Enable server" : "Disable server",
                                  `${enable ? "ENABLE" : "DISABLE"} ${id}`,
                                  {
                                    operation: "set_server",
                                    server: id,
                                    status: enable ? "enabled" : "disabled",
                                  },
                                );
                              }}
                            >
                              {lifecycle === "enabled" ? "Disable" : "Enable"}{" "}
                              {id}
                            </button>
                            <button
                              type="button"
                              className="button secondary"
                              disabled={locked}
                              onClick={() =>
                                confirm("Retire server", `RETIRE ${id}`, {
                                  operation: "set_server",
                                  server: id,
                                  status: "retired",
                                })
                              }
                            >
                              Retire {id}
                            </button>
                          </>
                        )}
                      </div>
                    </details>
                  );
                })}
              </Panel>
              <Panel title="Policy revisions" className="registry-editor">
                <label>
                  Policy source
                  <textarea
                    value={source}
                    maxLength={12000}
                    rows={8}
                    onChange={(event) => setSource(event.target.value)}
                  />
                </label>
                <button
                  type="button"
                  className="button"
                  disabled={locked || !source.trim()}
                  onClick={() =>
                    void run(() =>
                      post("policy", { revision: current, source }),
                    )
                  }
                >
                  Compile and admit policy
                </button>
                {policies.map(([digest, row]) => {
                  const policy = object(row);
                  const record = object(policy.record);
                  return (
                    <details key={digest}>
                      <summary>
                        {text(record.id)} · revision {display(record.version)} ·{" "}
                        {policy.retired
                          ? "retired"
                          : policy.validated
                            ? "validated"
                            : "draft"}
                      </summary>
                      <p>
                        <code>{digest}</code>
                      </p>
                      <div className="actions">
                        <button
                          type="button"
                          className="button secondary"
                          disabled={locked}
                          onClick={() =>
                            void run(async () => {
                              const payload = await api(
                                `/management/policies/${digest}`,
                              );
                              setSourceView(text(payload.source));
                              return { inspected_policy: digest };
                            })
                          }
                        >
                          Inspect policy {display(record.version)}
                        </button>
                        {!policy.validated && !policy.retired && (
                          <button
                            type="button"
                            className="button secondary"
                            disabled={locked}
                            onClick={() =>
                              void run(() =>
                                mutate(current, {
                                  operation: "validate_policy",
                                  digest,
                                }),
                              )
                            }
                          >
                            Validate policy {display(record.version)}
                          </button>
                        )}
                        {!policy.retired && (
                          <button
                            type="button"
                            className="button secondary"
                            disabled={locked}
                            onClick={() =>
                              confirm("Retire policy", `RETIRE ${digest}`, {
                                operation: "retire_policy",
                                digest,
                              })
                            }
                          >
                            Retire policy {display(record.version)}
                          </button>
                        )}
                      </div>
                    </details>
                  );
                })}
                {sourceView && <pre>{sourceView}</pre>}
                <div className="actions">
                  <label>
                    Original policy
                    <select
                      value={before}
                      onChange={(event) => setBefore(event.target.value)}
                    >
                      <option value="">Select policy</option>
                      {policies.map(([id, row]) => (
                        <option key={id} value={id}>
                          {text(object(object(row).record).id)}{" "}
                          {display(object(object(row).record).version)}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label>
                    Alternative policy
                    <select
                      value={after}
                      onChange={(event) => setAfter(event.target.value)}
                    >
                      <option value="">Select policy</option>
                      {policies.map(([id, row]) => (
                        <option key={id} value={id}>
                          {text(object(object(row).record).id)}{" "}
                          {display(object(object(row).record).version)}
                        </option>
                      ))}
                    </select>
                  </label>
                  <button
                    type="button"
                    className="button secondary"
                    disabled={locked || !before || !after}
                    onClick={() =>
                      void run(() => post("compare", { before, after }))
                    }
                  >
                    Compare policies
                  </button>
                </div>
              </Panel>
              <Panel title="Snapshot proposals" className="registry-snapshots">
                <p>
                  Transport launch selection requires the offline owner
                  maintenance command and a gateway restart. The controls below
                  select policy snapshots for future contexts.
                </p>
                {typeof registry.deployment === "string" && (
                  <Details
                    items={[
                      [
                        "Selected deployment",
                        <Digest key="deployment" value={registry.deployment} />,
                      ],
                    ]}
                  />
                )}
                <label>
                  Effective policy
                  <select
                    value={selection.policy}
                    onChange={(event) => setSelectedPolicy(event.target.value)}
                  >
                    <option value="">Select policy</option>
                    {policies.map(([id, row]) => (
                      <option key={id} value={id}>
                        {text(object(object(row).record).id)}{" "}
                        {display(object(object(row).record).version)}
                      </option>
                    ))}
                  </select>
                </label>
                {servers.map(([id]) => (
                  <label key={id}>
                    {id} server revision
                    <select
                      value={selection.servers[id] ?? ""}
                      onChange={(event) => {
                        const value = event.target.value;
                        setSelectedServers((previous) => ({
                          ...previous,
                          [id]: value,
                        }));
                      }}
                    >
                      <option value="">Excluded</option>
                      {revisions
                        .filter(
                          ([, row]) => object(object(row).record).server === id,
                        )
                        .map(([digest]) => (
                          <option key={digest} value={digest}>
                            {digest}
                          </option>
                        ))}
                    </select>
                  </label>
                ))}
                <div className="actions">
                  <button
                    type="button"
                    className="button secondary"
                    disabled={locked || !selection.policy}
                    onClick={() => void run(() => post("preview", selection))}
                  >
                    Preview impact
                  </button>
                  <button
                    type="button"
                    className="button"
                    disabled={locked || !selection.policy}
                    onClick={() =>
                      void run(() =>
                        mutate(current, {
                          operation: "create_snapshot",
                          snapshot: selection,
                        }),
                      )
                    }
                  >
                    Record snapshot
                  </button>
                </div>
                {entries(registry.snapshots).map(([digest, snapshot]) => {
                  const prior =
                    Array.isArray(registry.activated) &&
                    registry.activated.includes(digest);
                  const action = prior ? "Rollback" : "Activate";
                  return (
                    <details key={digest}>
                      <summary>
                        Snapshot {digest.slice(0, 12)}{" "}
                        {registry.default === digest ? "· default" : ""}{" "}
                        {registry.bound === digest ? "· bound" : ""}
                      </summary>
                      <JsonView value={snapshot} />
                      <div className="actions">
                        <button
                          type="button"
                          className="button secondary"
                          disabled={locked || registry.default === digest}
                          onClick={() =>
                            confirm(
                              `${action} configuration`,
                              `${action.toUpperCase()} ${digest}`,
                              {
                                operation: "activate",
                                digest,
                                rollback: prior,
                              },
                            )
                          }
                        >
                          {action} snapshot
                        </button>
                        {registry.default === digest && !registry.bound && (
                          <button
                            type="button"
                            className="button secondary"
                            disabled={locked}
                            onClick={() =>
                              confirm("Bind configuration", `BIND ${digest}`, {
                                operation: "bind",
                                digest,
                              })
                            }
                          >
                            Bind this context
                          </button>
                        )}
                      </div>
                    </details>
                  );
                })}
              </Panel>
              {failure && <Notice kind="error">{failure}</Notice>}
              {result && (
                <Panel title="Management result" className="registry-result">
                  <JsonView value={result} />
                </Panel>
              )}
            </>
          );
        }}
      </ResourceState>
      {pending && (
        <Confirmation
          title={pending.title}
          expected={pending.phrase}
          summary={
            <p>
              Review the selected revision and scope before committing this
              change.
            </p>
          }
          close={() => setPending(undefined)}
          confirm={async (confirmation) => {
            try {
              setResult(
                await mutate(pending.revision, pending.change, confirmation),
              );
            } finally {
              changed();
            }
          }}
        />
      )}
    </Page>
  );
}
