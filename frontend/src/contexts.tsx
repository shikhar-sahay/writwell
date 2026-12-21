import { type FormEvent, useEffect, useState } from "react";
import {
  api,
  ApiError,
  display,
  human,
  numeric,
  object,
  records,
  type RecordData,
  text,
  time,
  useResource,
} from "./api";
import type { WorkspaceProps } from "./operations";
import {
  Badge,
  Confirmation,
  Details,
  Digest,
  Notice,
  Page,
  Panel,
} from "./ui";

type Action = {
  title: string;
  phrase: string;
  data: RecordData;
  detail: string;
};

export function Contexts({
  epoch,
  session,
  changed,
  signedOut,
}: WorkspaceProps & { signedOut: () => void }) {
  const [refresh, setRefresh] = useState(0);
  const [action, setAction] = useState<Action & { revision: number }>();
  const [workflowId, setWorkflowId] = useState("");
  const [workflowBudget, setWorkflowBudget] = useState("1");
  const [parent, setParent] = useState("");
  const [principalId, setPrincipalId] = useState("");
  const [role, setRole] = useState("auditor");
  const [scope, setScope] = useState<string[]>([]);
  const state = useResource("/contexts", epoch + refresh);

  useEffect(() => {
    const interval = window.setInterval(
      () => setRefresh((value) => value + 1),
      8000,
    );
    return () => window.clearInterval(interval);
  }, []);

  const data = object(state.data);
  const revision = numeric(data.revision);
  const sessions = records(data.sessions);
  const workflows = records(data.workflows);
  const requests = records(data.requests);
  const logins = records(data.logins);
  const decisions = records(data.recent_decisions);
  const head = object(data.evidence_head);
  const principals = Object.entries(object(data.principals));
  const actor = object(data.actor);
  const propose = (next: Action) => {
    if (revision !== undefined) setAction({ ...next, revision });
  };
  function assignPrincipal(event: FormEvent) {
    event.preventDefault();
    if (!owner || !principalId) return;
    propose({
      title: "Assign scoped authority",
      phrase: `PRINCIPAL ${principalId}`,
      data: { action: "set_principal", id: principalId, role, sessions: scope },
      detail:
        principalId +
        " will have the " +
        human(role) +
        " role for " +
        (scope.length ? scope.join(", ") : "no sessions") +
        ". Earlier sign-ins and unconsumed grants from this principal lose authority.",
    });
  }
  const selected = sessions.find((row) => row.id === parent);
  const owner = actor.role === "owner";
  function consequences(kind: "session" | "workflow", id: string) {
    const children = workflows
      .filter((row) => object(row.workflow).session === id)
      .map((row) => text(row.id));
    const pending = requests.filter(
      (row) =>
        (kind === "session" ? row.session === id : row.workflow === id) &&
        ["pending", "approved"].includes(text(object(row.phase).phase)),
    ).length;
    const target =
      kind === "session" && children.length
        ? `Affected workflows ${children.join(", ")}. `
        : "";
    return (
      target +
      String(pending) +
      " pending or approved requests in this scope. " +
      "New governed attempts will be blocked. Committed attempts may still have effects."
    );
  }
  const buttons = (
    kind: "session" | "workflow",
    id: string,
    value: unknown,
    allowed: boolean,
  ) => {
    if (!allowed || ["revoked", "terminated", "expired"].includes(text(value)))
      return null;
    return ["active", "suspended", "terminated", "revoked"]
      .filter(
        (status) =>
          status !== value && (value !== "created" || status !== "suspended"),
      )
      .map((status) => (
        <button
          className="button secondary"
          type="button"
          key={status}
          onClick={() =>
            propose({
              title:
                status === "revoked"
                  ? `Revoke ${id}`
                  : status === "terminated"
                    ? `Terminate ${id}`
                    : `Update ${id}`,
              phrase: `${kind.toUpperCase()} ${id}`,
              data: { action: `set_${kind}`, id, status },
              detail:
                status === "active"
                  ? "Future requests still require the pinned policy, available budget and applicable approval."
                  : consequences(kind, id),
            })
          }
        >
          {status === "revoked"
            ? "Revoke"
            : status === "terminated"
              ? "Terminate"
              : status === "active"
                ? "Activate"
                : "Suspend"}
        </button>
      ));
  };
  function createWorkflow(event: FormEvent) {
    event.preventDefault();
    const budget = Number(workflowBudget);
    if (
      !selected?.can_operate ||
      !workflowId ||
      !Number.isSafeInteger(budget) ||
      budget < 1
    )
      return;
    propose({
      title: "Create workflow",
      phrase: `WORKFLOW ${workflowId}`,
      data: {
        action: "create_workflow",
        id: workflowId,
        session: parent,
        budget,
      },
      detail: `The workflow inherits the remaining budget and confidentiality of ${parent}.`,
    });
  }

  return (
    <Page
      eyebrow="Gateway authority"
      title="Authorization contexts"
      layout="authority-workspace"
    >
      {state.loading && !state.data && (
        <Notice>Loading committed context state…</Notice>
      )}
      {state.error && <Notice kind="error">{state.error}</Notice>}
      {revision !== undefined && !state.error && (
        <>
          <Panel title="Current authority" className="authority-summary">
            <Details
              items={[
                [
                  "Principal",
                  owner ? "Owner administrator" : display(actor.principal),
                ],
                ["Registry revision", revision],
                ...(owner
                  ? [
                      [
                        "Owner budget",
                        `${display(object(data.owner).used)} of ${display(object(data.owner).budget)}`,
                      ] as [string, string],
                      [
                        "Shared confidentiality",
                        human(object(data.owner).confidentiality),
                      ] as [string, string],
                      ["Evidence sequence", display(head.sequence)] as [
                        string,
                        string,
                      ],
                      [
                        "Evidence commitment",
                        <Digest key="context-head" value={head.commitment} />,
                      ] as [string, React.ReactNode],
                    ]
                  : []),
              ]}
            />
          </Panel>
          <Panel title="Sessions" className="context-list">
            {!sessions.length && <Notice>No sessions are visible.</Notice>}
            {sessions.map((row) => {
              const id = text(row.id);
              return (
                <details key={id}>
                  <summary>
                    {id} · {human(row.status)}
                  </summary>
                  <Details
                    items={[
                      ["Snapshot", <Digest key={id} value={row.snapshot} />],
                      ["Workflow", display(row.workflow)],
                      [
                        "Budget",
                        `${display(row.used)} of ${display(row.budget)}`,
                      ],
                      ["Confidentiality", human(row.confidentiality)],
                      ["Revision", display(row.revision)],
                      ["Expires", time(row.expires_at)],
                    ]}
                  />
                  <div className="actions">
                    {buttons("session", id, row.status, owner)}
                  </div>
                </details>
              );
            })}
          </Panel>
          <Panel title="Workflows" className="context-list">
            {!workflows.length && <Notice>No workflows are visible.</Notice>}
            {workflows.map((row) => {
              const id = text(row.id);
              const workflow = object(row.workflow);
              const parent = sessions.find(
                (item) => item.id === workflow.session,
              );
              return (
                <details key={id}>
                  <summary>
                    {id} · {human(workflow.status)}
                  </summary>
                  <Details
                    items={[
                      ["Parent session", display(workflow.session)],
                      [
                        "Budget",
                        `${display(workflow.used)} of ${display(workflow.budget)}`,
                      ],
                      [
                        "Session confidentiality",
                        human(parent?.confidentiality),
                      ],
                      ["Revision", display(workflow.revision)],
                    ]}
                  />
                  <div className="actions">
                    {buttons(
                      "workflow",
                      id,
                      workflow.status,
                      parent?.can_operate === true,
                    )}
                  </div>
                </details>
              );
            })}
            {sessions.some((item) => item.can_operate) && (
              <form className="form-stack" onSubmit={createWorkflow}>
                <label>
                  Parent session
                  <select
                    required
                    value={parent}
                    onChange={(event) => setParent(event.target.value)}
                  >
                    <option value="">Select session</option>
                    {sessions
                      .filter((row) => row.can_operate)
                      .map((row) => (
                        <option key={text(row.id)} value={text(row.id)}>
                          {text(row.id)}
                        </option>
                      ))}
                  </select>
                </label>
                <label>
                  Workflow identity
                  <input
                    required
                    maxLength={64}
                    value={workflowId}
                    onChange={(event) => setWorkflowId(event.target.value)}
                  />
                </label>
                <label>
                  Workflow budget
                  <input
                    required
                    type="number"
                    min="1"
                    value={workflowBudget}
                    onChange={(event) => setWorkflowBudget(event.target.value)}
                  />
                </label>
                <button type="submit" className="button">
                  Create workflow
                </button>
              </form>
            )}
          </Panel>
          <Panel title="Approvals and executions" className="context-activity">
            {!requests.length && (
              <Notice>No approvals or executions are visible.</Notice>
            )}
            {requests.map((row) => {
              const id = text(row.id);
              const phase = object(row.phase);
              const eligible = sessions.some(
                (item) => item.id === row.session && item.can_operate,
              );
              return (
                <details key={id}>
                  <summary>
                    {text(row.tool)} · {text(row.session)} ·{" "}
                    {human(phase.outcome ?? phase.phase)}
                  </summary>
                  <Details
                    items={[
                      ["Request", id],
                      ["Workflow", display(row.workflow)],
                      ["Server", display(row.server)],
                      ["Ingress", human(row.ingress)],
                      ["Upstream transport", human(row.upstream)],
                      ["Generation", display(row.generation)],
                      [
                        "Snapshot",
                        <Digest key="snapshot" value={row.snapshot} />,
                      ],
                      ["Action", display(row.action)],
                      [
                        "Request commitment",
                        <Digest key={id} value={row.commitment} />,
                      ],
                      ["Expires", time(row.expires_at)],
                    ]}
                  />
                  {eligible &&
                    ["pending", "approved"].includes(text(phase.phase)) && (
                      <div className="actions">
                        {[true, false]
                          .filter(
                            (approve) => !approve || phase.phase === "pending",
                          )
                          .map((approve) => (
                            <button
                              type="button"
                              className="button secondary"
                              key={String(approve)}
                              onClick={() =>
                                propose({
                                  title: approve
                                    ? "Approve exact request"
                                    : "Revoke grant",
                                  phrase: `${approve ? "APPROVE" : "REVOKE"} ${id}`,
                                  data: {
                                    action: "review",
                                    id,
                                    commitment: row.commitment,
                                    approve,
                                  },
                                  detail: `Request ${id} in ${text(row.session)} for ${text(row.tool)}. Approval requires exact resubmission.`,
                                })
                              }
                            >
                              {approve ? "Approve" : "Revoke"}
                            </button>
                          ))}
                      </div>
                    )}
                </details>
              );
            })}
          </Panel>
          <Panel
            title="Recent authorization decisions"
            className="context-activity"
          >
            <p>
              Recent signed decision metadata visible within your session scope.
            </p>
            {!decisions.length && (
              <Notice>No recent decisions are visible.</Notice>
            )}
            {decisions.map((entry) => (
              <details key={text(String(entry.sequence))}>
                <summary>
                  {display(entry.session)} / {human(entry.decision)}
                </summary>
                <Details
                  items={[
                    ["Receipt sequence", display(entry.sequence)],
                    ["Workflow", display(entry.workflow)],
                    [
                      "Endpoint",
                      `${display(entry.server)} / ${display(entry.tool)}`,
                    ],
                    ["Policy reason", human(entry.reason)],
                  ]}
                />
              </details>
            ))}
          </Panel>
          {owner && (
            <Panel title="Operator principals" className="context-principals">
              <form className="form-stack" onSubmit={assignPrincipal}>
                <label>
                  Principal identity
                  <input
                    required
                    maxLength={64}
                    value={principalId}
                    onChange={(event) => setPrincipalId(event.target.value)}
                  />
                </label>
                <label>
                  Assigned role
                  <select
                    value={role}
                    onChange={(event) => setRole(event.target.value)}
                  >
                    <option value="auditor">Auditor</option>
                    <option value="security_operator">Security operator</option>
                  </select>
                </label>
                <label>
                  Authorized sessions
                  <select
                    multiple
                    value={scope}
                    onChange={(event) =>
                      setScope(
                        Array.from(
                          event.target.selectedOptions,
                          (option) => option.value,
                        ),
                      )
                    }
                  >
                    {sessions.map((row) => (
                      <option key={text(row.id)} value={text(row.id)}>
                        {text(row.id)}
                      </option>
                    ))}
                  </select>
                </label>
                <button className="button" type="submit">
                  Assign authority
                </button>
              </form>
              {!principals.length && (
                <Notice>No scoped principals are enrolled.</Notice>
              )}
              {principals.map(([id, value]) => {
                const principal = object(value);
                return (
                  <details key={id}>
                    <summary>
                      {id} · {human(principal.role)} ·{" "}
                      {principal.revoked ? "revoked" : "active"}
                    </summary>
                    <p>
                      Sessions{" "}
                      {Array.isArray(principal.sessions)
                        ? principal.sessions.join(", ")
                        : "Unavailable"}
                    </p>
                    {!principal.revoked && (
                      <button
                        type="button"
                        className="button secondary"
                        onClick={() =>
                          propose({
                            title: `Revoke ${id}`,
                            phrase: `PRINCIPAL ${id}`,
                            data: { action: "revoke_principal", id },
                            detail:
                              "Existing sessions and unconsumed approvals from this principal will lose authority.",
                          })
                        }
                      >
                        Revoke principal
                      </button>
                    )}
                    {logins
                      .filter((login) => login.principal === id)
                      .map((login) => (
                        <div key={text(login.id)}>
                          <Badge value={login.active ? "active" : "revoked"} />{" "}
                          Expires {time(login.expires_at)}
                          {login.active === true && (
                            <button
                              type="button"
                              className="button secondary"
                              onClick={() =>
                                propose({
                                  title: `Revoke a sign-in for ${id}`,
                                  phrase: `LOGIN ${text(login.id)}`,
                                  data: {
                                    action: "revoke_login",
                                    id: login.id,
                                  },
                                  detail:
                                    "This authentication session will lose access immediately after commitment.",
                                })
                              }
                            >
                              Revoke operator session
                            </button>
                          )}
                        </div>
                      ))}
                  </details>
                );
              })}
            </Panel>
          )}
        </>
      )}
      {action && revision !== undefined && (
        <Confirmation
          title={action.title}
          expected={action.phrase}
          summary={<p>{action.detail}</p>}
          close={() => setAction(undefined)}
          confirm={async (phrase) => {
            try {
              await api("/contexts", {
                body: {
                  revision: action.revision,
                  change: action.data,
                  confirmation: phrase,
                },
                csrf: session.csrf,
              });
            } catch (error) {
              if (error instanceof ApiError && error.status === 401)
                signedOut();
              throw error;
            } finally {
              changed();
            }
          }}
        />
      )}
    </Page>
  );
}
