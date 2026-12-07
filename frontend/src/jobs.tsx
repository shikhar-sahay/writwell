import { useEffect, useState } from "react";
import { api, type Operator, type RecordData, text } from "./api";
import { Badge, Notice } from "./ui";

export function useJob(session: Operator) {
  const [job, setJob] = useState<RecordData>();
  const [error, setError] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const jobId = text(job?.id, "");
  const pending =
    !!job &&
    ["queued", "running", "cancel_requested"].includes(text(job.status));
  useEffect(() => {
    if (!jobId || !pending) return;
    const controller = new AbortController();
    let timer: number | undefined;
    function poll() {
      api(`/jobs/${jobId}`, { signal: controller.signal }).then(
        (response) => {
          if (controller.signal.aborted) return;
          setJob(response);
          if (
            ["queued", "running", "cancel_requested"].includes(
              text(response.status),
            )
          )
            timer = window.setTimeout(poll, 380);
        },
        (error: unknown) => {
          if (!controller.signal.aborted)
            setError(
              error instanceof Error
                ? error.message
                : "Analysis status is unavailable.",
            );
        },
      );
    }
    timer = window.setTimeout(poll, 250);
    return () => {
      controller.abort();
      window.clearTimeout(timer);
    };
  }, [jobId, pending]);
  return {
    job,
    error,
    pending,
    submitting,
    async run(body: RecordData) {
      setSubmitting(true);
      setJob(undefined);
      setError("");
      try {
        setJob(await api("/jobs", { body, csrf: session.csrf }));
      } catch (error) {
        setError(
          error instanceof Error ? error.message : "Analysis could not start.",
        );
      } finally {
        setSubmitting(false);
      }
    },
    async cancel() {
      if (!jobId) return;
      try {
        setJob(
          await api(`/jobs/${jobId}/cancel`, { body: {}, csrf: session.csrf }),
        );
      } catch (error) {
        setError(
          error instanceof Error
            ? error.message
            : "Cancellation could not be confirmed.",
        );
      }
    },
  };
}

export function JobState({
  controller,
}: {
  controller: ReturnType<typeof useJob>;
}) {
  if (controller.error) return <Notice kind="error">{controller.error}</Notice>;
  if (!controller.job)
    return controller.submitting ? <Notice>Submitting analysis…</Notice> : null;
  const status = text(controller.job.status);
  return (
    <div className="job-state" role="status">
      <Badge value={status} />
      {status === "failed" && (
        <Notice kind="error">
          {text(controller.job.error, "Analysis failed.")}
        </Notice>
      )}
      {status === "cancel_requested" && (
        <p>
          Cancellation requested. The bounded computation may still finish
          before its result is discarded.
        </p>
      )}
      {controller.pending && status !== "cancel_requested" && (
        <button
          type="button"
          className="text-button"
          onClick={controller.cancel}
        >
          Cancel job
        </button>
      )}
    </div>
  );
}
