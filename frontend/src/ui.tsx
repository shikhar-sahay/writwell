import {
  type FormEvent,
  type MouseEvent,
  type ReactNode,
  useEffect,
  useRef,
  useState,
} from "react";
import { display, formatted, human, type RecordData, text, time } from "./api";

export function useModal() {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const dialog = ref.current;
    const opener = document.activeElement;
    dialog?.showModal();
    return () => {
      dialog?.close();
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus();
    };
  }, []);
  return ref;
}

export function go(path: string) {
  if (window.location.pathname !== path) {
    window.history.pushState({}, "", path);
    window.dispatchEvent(new PopStateEvent("popstate"));
  }
}

export function Link({
  href,
  children,
  className,
  current,
  label,
}: {
  href: string;
  children: ReactNode;
  className?: string;
  current?: boolean;
  label?: string;
}) {
  function follow(event: MouseEvent<HTMLAnchorElement>) {
    if (
      event.button !== 0 ||
      event.metaKey ||
      event.ctrlKey ||
      event.shiftKey ||
      event.altKey
    )
      return;
    event.preventDefault();
    go(href);
  }
  return (
    <a
      aria-label={label}
      title={label}
      aria-current={current ? "page" : undefined}
      href={href}
      onClick={follow}
      className={className}
    >
      {children}
    </a>
  );
}

export function Page({
  eyebrow,
  title,
  description,
  actions,
  layout,
  children,
}: {
  eyebrow: string;
  title: string;
  description?: string;
  actions?: ReactNode;
  layout?: string;
  children: ReactNode;
}) {
  return (
    <>
      <header className="page-heading">
        <div>
          <p className="kicker">{eyebrow}</p>
          <h1>{title}</h1>
          {description && <p className="lede">{description}</p>}
        </div>
        {actions && <div className="actions">{actions}</div>}
      </header>
      <div className={`page-content ${layout ?? ""}`}>{children}</div>
    </>
  );
}

export function Panel({
  title,
  aside,
  className,
  children,
}: {
  title: string;
  aside?: ReactNode;
  className?: string;
  children: ReactNode;
}) {
  return (
    <section className={`panel ${className ?? ""}`}>
      <header className="panel-heading">
        <h2>{title}</h2>
        {aside}
      </header>
      {children}
    </section>
  );
}

export function Notice({
  kind = "plain",
  children,
}: {
  kind?: "plain" | "error" | "pending";
  children: ReactNode;
}) {
  return (
    <div
      className={`notice ${kind}`}
      role={kind === "error" ? "alert" : "status"}
    >
      {children}
    </div>
  );
}

export function Badge({ value }: { value: unknown }) {
  const key = text(value, "unavailable");
  const tone = /^deny$|denied|invalid|failed|revoked|violated/.test(key)
    ? "bad"
    : /unknown|pending|inconclusive|incomplete|disconnected|expired|unanchored/.test(
          key,
        )
      ? "watch"
      : /(^allow$|^valid$|^ready$|success|anchored|connected|matched|reproduced|active|consumed)/.test(
            key,
          )
        ? "good"
        : "plain";
  return (
    <span className={`badge ${tone}`}>
      <span aria-hidden="true" />
      {human(key)}
    </span>
  );
}

export function Details({ items }: { items: Array<[string, ReactNode]> }) {
  return (
    <dl className="details">
      {items.map(([key, value]) => (
        <div key={key}>
          <dt>{key}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}

export function Digest({ value }: { value: unknown }) {
  const label = text(value, "");
  const [copied, setCopied] = useState(false);
  const [expanded, setExpanded] = useState(false);
  if (!label) return <span className="muted">Unavailable</span>;
  return (
    <span className="digest">
      <button
        className="text-button mono"
        title={label}
        type="button"
        aria-expanded={expanded}
        onClick={() => setExpanded(!expanded)}
      >
        {expanded || label.length <= 20
          ? label
          : `${label.slice(0, 12)}…${label.slice(-6)}`}
      </button>
      <button
        className="copy"
        type="button"
        aria-label="Copy full value"
        onClick={() => {
          navigator.clipboard.writeText(label).then(
            () => setCopied(true),
            () => setExpanded(true),
          );
        }}
      >
        {copied ? "Copied" : "Copy"}
      </button>
    </span>
  );
}

export function JsonView({
  value,
  label = "Structured details",
}: {
  value: unknown;
  label?: string;
}) {
  return (
    <section aria-label={label}>
      <pre className="code">{formatted(value)}</pre>
    </section>
  );
}

export interface Column<T> {
  heading: string;
  render: (row: T) => ReactNode;
}
export function Table<T>({
  rows,
  columns,
  identity,
  name,
  empty = "No records match this view.",
}: {
  rows: T[];
  columns: Column<T>[];
  identity: (row: T) => string;
  name: string;
  empty?: string;
}) {
  if (rows.length === 0) return <Notice>{empty}</Notice>;
  return (
    <div className="table-wrap">
      <table>
        <caption className="sr-only">{name}</caption>
        <thead>
          <tr>
            {columns.map((column) => (
              <th scope="col" key={column.heading}>
                {column.heading}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={identity(row)}>
              {columns.map((column) => (
                <td key={column.heading}>{column.render(row)}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function RecordTime({ row }: { row: RecordData }) {
  return (
    <span className="small">{time(row.updated_at ?? row.created_at)}</span>
  );
}

export function Confirmation({
  title,
  expected,
  summary,
  close,
  confirm,
}: {
  title: string;
  expected: string;
  summary: ReactNode;
  close: () => void;
  confirm: (phrase: string) => Promise<void>;
}) {
  const dialog = useModal();
  const [phrase, setPhrase] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  async function submit(event: FormEvent) {
    event.preventDefault();
    if (busy || phrase !== expected) return;
    setBusy(true);
    setError("");
    try {
      await confirm(phrase);
      close();
    } catch (error) {
      setError(
        error instanceof Error ? error.message : "The operation failed.",
      );
      setBusy(false);
    }
  }
  return (
    <dialog
      ref={dialog}
      aria-labelledby="confirm-heading"
      onCancel={(event) => {
        event.preventDefault();
        if (!busy) close();
      }}
    >
      <form onSubmit={submit}>
        <h2 className="confirmation-heading" id="confirm-heading">
          {title}
        </h2>
        {summary}
        <p className="confirmation-copy">
          Type <code>{expected}</code> to confirm.
        </p>
        <label>
          Confirmation phrase
          <input
            value={phrase}
            onChange={(event) => setPhrase(event.target.value)}
            autoComplete="off"
            spellCheck={false}
            required
          />
        </label>
        {error && <Notice kind="error">{error}</Notice>}
        <div className="actions">
          <button
            type="button"
            className="button secondary"
            disabled={busy}
            onClick={close}
          >
            Cancel
          </button>
          <button
            type="submit"
            className="button"
            disabled={busy || phrase !== expected}
          >
            {busy ? "Submitting…" : "Confirm decision"}
          </button>
        </div>
      </form>
    </dialog>
  );
}

export function EvidenceLink({ sequence }: { sequence: unknown }) {
  return (
    <Link href={`/evidence/receipts/${display(sequence)}`} className="mono">
      #{display(sequence)}
    </Link>
  );
}
