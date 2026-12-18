import { type FormEvent, lazy, Suspense, useEffect, useState } from "react";
import monogram from "../../assets/brand/monogram-dark.svg";
import {
  api,
  ApiError,
  numeric,
  object,
  operator,
  type Operator,
  time,
  useResource,
} from "./api";
import {
  Approvals,
  Contracts,
  Overview,
  Sessions,
  Settings,
} from "./operations";
import { Badge, Link, Notice } from "./ui";
import { Workflow } from "./workflow";
import { Management } from "./management";
import { Contexts } from "./contexts";

const Analysis = lazy(() => import("./analysis"));
const Evidence = lazy(() => import("./evidence"));
const navigation = [
  ["/overview", "Overview", "◫"],
  ["/contexts", "Authorization contexts", "▦"],
  ["/sessions", "Live Sessions", "▤"],
  ["/workflow", "Workflow", "↳"],
  ["/management", "Management", "≋"],
  ["/contracts", "Contracts", "◇"],
  ["/approvals", "Approvals", "✓"],
  ["/replay", "Replay Lab", "⇆"],
  ["/verification", "Verification", "⊙"],
  ["/evidence", "Evidence", "≡"],
  ["/settings", "Settings", "⚙"],
] as const;

export function SignIn({
  connect,
}: {
  connect: (code: string) => Promise<void>;
}) {
  const [code, setCode] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  async function submit(event: FormEvent) {
    event.preventDefault();
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      await connect(code.trim());
      setCode("");
    } catch (error) {
      setError(error instanceof Error ? error.message : "Sign-in failed.");
    } finally {
      setBusy(false);
    }
  }
  return (
    <main id="main" tabIndex={-1} className="sign-in">
      <section className="sign-story">
        <div className="brand">
          <img src={monogram} width="38" height="38" alt="" />
          <span>writwell.</span>
        </div>
        <div>
          <p className="kicker">Operator workstation</p>
          <h1>
            Autonomy,
            <br /> duly authorized.
          </h1>
          <p className="lede">
            Review execution decisions, inspect signed evidence, and test policy
            on your machine.
          </p>
        </div>
        <div className="sign-footer">Define. Enforce. Verify.</div>
      </section>
      <section className="sign-form">
        <p className="kicker">Local access</p>
        <h2>Connect as operator</h2>
        <p>Enter the one-use code shown in the workstation terminal.</p>
        <form onSubmit={submit}>
          <label>
            Workstation code
            <input
              type="password"
              name="code"
              autoComplete="off"
              spellCheck={false}
              required
              value={code}
              onChange={(event) => setCode(event.target.value)}
            />
          </label>
          {error && <Notice kind="error">{error}</Notice>}
          <button
            className="button"
            type="submit"
            disabled={busy || !code.trim()}
          >
            {busy ? "Connecting…" : "Connect workstation"}
          </button>
        </form>
      </section>
    </main>
  );
}

export function App() {
  const [session, setSession] = useState<Operator | null>(null);
  const [initial, setInitial] = useState(true);
  const [initialError, setInitialError] = useState("");
  useEffect(() => {
    const controller = new AbortController();
    api("/auth", { signal: controller.signal })
      .then((value) => setSession(operator(value)))
      .catch((error: unknown) => {
        if (
          !controller.signal.aborted &&
          !(error instanceof ApiError && error.status === 401)
        ) {
          setInitialError(
            "The workstation HTTP service is unavailable. Retry after the service is ready.",
          );
        }
      })
      .finally(() => {
        if (!controller.signal.aborted) setInitial(false);
      });
    return () => controller.abort();
  }, []);
  if (initial)
    return (
      <main id="main" className="loading-shell">
        <Notice>Connecting to the workstation…</Notice>
      </main>
    );
  return (
    <>
      <a className="skip-link" href="#main">
        Skip to main content
      </a>
      {session ? (
        <Workspace session={session} signedOut={() => setSession(null)} />
      ) : (
        <>
          {initialError && (
            <div className="startup-error">
              <Notice kind="error">
                {initialError}{" "}
                <button
                  type="button"
                  className="text-button"
                  onClick={() => location.reload()}
                >
                  Retry
                </button>
              </Notice>
            </div>
          )}
          <SignIn
            connect={async (code) => {
              setSession(
                operator(await api("/auth/bootstrap", { body: { code } })),
              );
              setInitialError("");
            }}
          />
        </>
      )}
    </>
  );
}

function Workspace({
  session,
  signedOut,
}: {
  session: Operator;
  signedOut: () => void;
}) {
  const [path, setPath] = useState(
    window.location.pathname === "/" ? "/overview" : window.location.pathname,
  );
  const [compact, setCompact] = useState(() => {
    try {
      return window.localStorage.getItem("writwell.sidebar") === "compact";
    } catch {
      return false;
    }
  });
  function changeSidebar(value: boolean) {
    setCompact(value);
    try {
      window.localStorage.setItem(
        "writwell.sidebar",
        value ? "compact" : "expanded",
      );
    } catch {
      // The preference stays in memory if browser storage is unavailable.
    }
  }
  const [mobileOpen, setMobileOpen] = useState(false);
  const [epoch, setEpoch] = useState(0);
  const [stale, setStale] = useState(false);
  const [logoutError, setLogoutError] = useState("");
  const runtime = useResource(session.scoped ? null : "/runtime", epoch);
  useEffect(() => {
    function navigate() {
      setPath(
        window.location.pathname === "/"
          ? "/overview"
          : window.location.pathname,
      );
      setMobileOpen(false);
      window.scrollTo(0, 0);
    }
    window.addEventListener("popstate", navigate);
    return () => window.removeEventListener("popstate", navigate);
  }, []);
  useEffect(() => {
    if (session.scoped) return;
    const stream = new EventSource("/api/v1/events");
    function snapshot() {
      setStale(false);
      setEpoch((value) => value + 1);
    }
    stream.addEventListener("snapshot", snapshot);
    stream.addEventListener("heartbeat", () => setStale(false));
    stream.onerror = () => {
      setStale(true);
      setEpoch((value) => value + 1);
    };
    const interval = window.setInterval(
      () => setEpoch((value) => value + 1),
      12_000,
    );
    return () => {
      stream.close();
      window.clearInterval(interval);
    };
  }, [session.scoped]);
  useEffect(() => {
    const expiry = window.setTimeout(
      signedOut,
      Math.max(0, session.expires_at * 1000 - Date.now()),
    );
    return () => window.clearTimeout(expiry);
  }, [session.expires_at, signedOut]);
  const routes = session.scoped
    ? navigation.filter(([href]) => href === "/contexts")
    : navigation;
  const visible = session.scoped
    ? routes[0]
    : routes.find(([href]) => path === href || path.startsWith(`${href}/`));
  const live = object(runtime.data?.latest);
  const pending = numeric(object(live.session).pending);
  const changed = () => setEpoch((value) => value + 1);
  const props = { path, epoch, session, changed };
  return (
    <div className={`workspace ${compact ? "compact-nav" : ""}`}>
      <aside className={`sidebar ${mobileOpen ? "mobile-open" : ""}`}>
        <Link href="/overview" className="brand">
          <img src={monogram} width="31" height="31" alt="" />
          <span>writwell.</span>
        </Link>
        <div className="nav-rule" />
        <nav aria-label="Workstation navigation">
          {routes.map(([href, label, glyph]) => (
            <Link
              key={href}
              href={href}
              className="nav-item"
              current={visible?.[0] === href}
            >
              <span className="nav-symbol" aria-hidden="true">
                {glyph}
              </span>
              <span className="nav-label">{label}</span>
              {href === "/approvals" &&
                pending !== undefined &&
                pending > 0 && (
                  <span className="pending-count">
                    {pending}
                    <span className="sr-only"> pending approvals</span>
                  </span>
                )}
            </Link>
          ))}
        </nav>
        <div className="sidebar-footer">
          <p>Define. Enforce. Verify.</p>
          <button
            className="text-button"
            type="button"
            onClick={() => changeSidebar(!compact)}
          >
            {compact ? "Expand sidebar" : "Collapse sidebar"}
          </button>
        </div>
      </aside>
      <div className="desktop">
        <header className="topbar">
          <button
            className="button secondary mobile-toggle"
            type="button"
            aria-expanded={mobileOpen}
            aria-label="Toggle navigation"
            onClick={() => setMobileOpen(!mobileOpen)}
          >
            Menu
          </button>
          <div className="breadcrumb">
            <span>Workstation</span>
            <span aria-hidden="true">/</span>
            <strong>{visible?.[1] ?? "Unknown route"}</strong>
          </div>
          <div className="account">
            <Badge
              value={
                runtime.error || stale
                  ? "stale"
                  : (runtime.data?.connection ?? "connecting")
              }
            />
            <span className="operator-label">Local operator</span>
            <button
              className="text-button"
              type="button"
              onClick={async () => {
                try {
                  await api("/auth/logout", { body: {}, csrf: session.csrf });
                  signedOut();
                } catch (error) {
                  if (error instanceof ApiError && error.status === 401)
                    signedOut();
                  else setLogoutError("Logout could not be confirmed. Retry.");
                }
              }}
            >
              Sign out
            </button>
          </div>
        </header>
        <main id="main" tabIndex={-1} className="main">
          {logoutError && <Notice kind="error">{logoutError}</Notice>}
          {runtime.error && (
            <Notice kind="error">
              {runtime.error} Any previous data are stale.
            </Notice>
          )}
          {stale && !runtime.error && (
            <Notice kind="pending">
              Live stream interrupted. Refreshing committed state periodically.
            </Notice>
          )}
          <Suspense fallback={<Notice>Loading workspace…</Notice>}>
            {visible?.[0] === "/overview" && (
              <Overview
                runtime={runtime.data}
                epoch={epoch}
                refresh={changed}
              />
            )}
            {visible?.[0] === "/sessions" && <Sessions {...props} />}
            {visible?.[0] === "/workflow" && <Workflow {...props} />}
            {visible?.[0] === "/contexts" && (
              <Contexts {...props} signedOut={signedOut} />
            )}
            {visible?.[0] === "/management" && <Management {...props} />}
            {visible?.[0] === "/contracts" && <Contracts {...props} />}
            {visible?.[0] === "/approvals" && <Approvals {...props} />}
            {visible?.[0] === "/evidence" && <Evidence {...props} />}
            {(visible?.[0] === "/replay" ||
              visible?.[0] === "/verification") && <Analysis {...props} />}
            {visible?.[0] === "/settings" && (
              <Settings
                {...props}
                expires={time(session.expires_at)}
                compact={compact}
                changeSidebar={changeSidebar}
              />
            )}
            {!visible && (
              <Notice kind="error">
                This workstation page is unavailable.{" "}
                <Link href="/overview">Open overview</Link>
              </Notice>
            )}
          </Suspense>
        </main>
      </div>
    </div>
  );
}
