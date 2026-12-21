import { useState } from "react";
import {
  api,
  display,
  human,
  numeric,
  object,
  records,
  text,
  time,
  useResource,
} from "./api";
import { ResourceState, type WorkspaceProps } from "./operations";
import {
  Badge,
  Confirmation,
  Details,
  Digest,
  Link,
  Notice,
  Page,
  Panel,
  Table,
} from "./ui";

export function Workflow({ epoch, session, changed }: WorkspaceProps) {
  const resource = useResource("/workflow", epoch);
  const current = object(object(resource.data?.session).workflow);
  const workflowId = text(current.id, "");
  const ledger = useResource(workflowId ? "/requests" : null, epoch);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [termination, setTermination] = useState<{
    id: string;
    revision: number;
  }>();
  async function mutate(
    action: string,
    id: string,
    revision: number,
    confirmation?: string,
  ) {
    try {
      await api(`/workflow/${encodeURIComponent(id)}/transition`, {
        csrf: session.csrf,
        body: { action, revision, confirmation },
      });
    } finally {
      changed();
    }
  }
  async function submit(action: string, revision: number) {
    setBusy(true);
    setError("");
    try {
      await mutate(action, workflowId, revision);
    } catch (failure) {
      setError(
        failure instanceof Error
          ? failure.message
          : "The workflow update failed.",
      );
    } finally {
      setBusy(false);
    }
  }
  return (
    <Page
      eyebrow="Runtime operations"
      title="Workflow"
      layout="workflow-workspace"
    >
      <ResourceState state={resource}>
        {(data) => {
          if (!workflowId)
            return <Notice>This gateway uses a standalone session.</Notice>;
          const info = object(data.session);
          const head = object(object(data.evidence).head);
          const revision = numeric(current.revision);
          const status = text(current.status);
          const action =
            status === "configured"
              ? "Create"
              : status === "created"
                ? "Activate"
                : status === "active"
                  ? "Pause"
                  : status === "paused"
                    ? "Resume"
                    : undefined;
          const locked = busy || Boolean(resource.error);
          const witness = text(data.first_confidential_reservation, "");
          return (
            <>
              <Panel
                title="Committed workflow"
                className="inspector"
                aside={<Badge value={status} />}
              >
                <Details
                  items={[
                    ["Workflow ID", workflowId],
                    ...(object(info.management).bound
                      ? ([
                          [
                            "Bound snapshot",
                            <Digest
                              key="bound"
                              value={object(info.management).bound}
                            />,
                          ],
                          [
                            "Default snapshot",
                            <Digest
                              key="default"
                              value={object(info.management).default}
                            />,
                          ],
                        ] as [string, React.ReactNode][])
                      : []),
                    ["Revision", display(revision)],
                    [
                      "Contract",
                      <Digest key="contract" value={info.contract} />,
                    ],
                    [
                      "Associated session",
                      <Link
                        key="session"
                        href={`/sessions/${encodeURIComponent(text(info.session))}`}
                      >
                        {text(info.session)}
                      </Link>,
                    ],
                    [
                      "Reservations",
                      `${display(info.consumed)} of ${display(info.budget)}`,
                    ],
                    ["Confidentiality", human(info.confidentiality)],
                    [
                      "Pending approvals",
                      <Link key="approvals" href="/approvals">
                        {display(info.pending)}
                      </Link>,
                    ],
                    ["Unknown outcomes", display(info.unknown)],
                    ["Expires", time(info.expires_at)],
                    [
                      "Signed evidence head",
                      <Link key="evidence" href="/evidence">
                        {display(head.sequence)}
                      </Link>,
                    ],
                  ]}
                />
                {error && <Notice kind="error">{error}</Notice>}
                {action && revision !== undefined && (
                  <div className="panel-actions">
                    <button
                      type="button"
                      className="button"
                      disabled={locked}
                      onClick={() =>
                        void submit(action.toLowerCase(), revision)
                      }
                    >
                      {action} workflow
                    </button>
                    {status !== "configured" && (
                      <button
                        type="button"
                        className="button secondary"
                        disabled={locked}
                        onClick={() =>
                          setTermination({ id: workflowId, revision })
                        }
                      >
                        Terminate workflow
                      </button>
                    )}
                  </div>
                )}
              </Panel>
              <Panel
                title="Confidentiality and recent requests"
                className="workflow-ledger"
              >
                {witness && (
                  <Notice>
                    Reservation{" "}
                    <Link
                      href={`/sessions/${encodeURIComponent(text(info.session))}/requests/${encodeURIComponent(witness)}`}
                    >
                      {witness}
                    </Link>{" "}
                    introduced confidential or restricted influence. Later
                    transfers are checked against the accumulated classification
                    and the destination clearance. The ledger records the policy
                    decision before dispatch.
                  </Notice>
                )}
                <ResourceState state={ledger}>
                  {(entries) => (
                    <Table
                      name="Recent workflow requests"
                      rows={records(entries.entries)}
                      identity={(row) => text(row.id)}
                      columns={[
                        {
                          heading: "Resource",
                          render: (row) =>
                            text(object(object(row.binding).selector).resource),
                        },
                        {
                          heading: "Outcome",
                          render: (row) => human(row.phase),
                        },
                        {
                          heading: "Policy reason",
                          render: (row) => human(row.reason),
                        },
                      ]}
                    />
                  )}
                </ResourceState>
                <p>
                  <Link
                    href={`/sessions/${encodeURIComponent(text(info.session))}`}
                  >
                    Open full session history
                  </Link>
                </p>
              </Panel>
            </>
          );
        }}
      </ResourceState>
      {termination && (
        <Confirmation
          title="Terminate workflow"
          expected={`TERMINATE ${termination.id}`}
          summary={
            <p>
              Termination is permanent and blocks new attempts. An attempt
              already committed may have produced an upstream effect.
            </p>
          }
          close={() => setTermination(undefined)}
          confirm={(phrase) =>
            mutate("terminate", termination.id, termination.revision, phrase)
          }
        />
      )}
    </Page>
  );
}
