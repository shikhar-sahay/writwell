import {
  type FormEvent,
  lazy,
  Suspense,
  useEffect,
  useRef,
  useState,
} from "react";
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
import { type AppearancePreferences, useAppearance } from "./appearance";
import { CommandPalette, Icon, navigation, shortcut } from "./navigation";

const Analysis = lazy(() => import("./analysis"));
const Evidence = lazy(() => import("./evidence"));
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
        <div className="sign-intro">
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
      <section className="sign-form" aria-label="Local pairing">
        <p className="kicker">Local access</p>
        <h2>Connect as operator</h2>
        <p>
          Paste the one-use code from the terminal that started this
          workstation. The code expires in two minutes. Restart the launcher if
          the code has expired.
        </p>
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
  const preferences = useAppearance();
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
        <Workspace
          session={session}
          preferences={preferences}
          signedOut={() => setSession(null)}
        />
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
  preferences,
}: {
  session: Operator;
  preferences: AppearancePreferences;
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
  const [palette, setPalette] = useState(false);
  const menu = useRef<HTMLButtonElement>(null);
  const sidebar = useRef<HTMLElement>(null);
  useEffect(() => {
    if (mobileOpen)
      sidebar.current?.querySelector<HTMLAnchorElement>("nav a")?.focus();
    function keyboard(event: KeyboardEvent) {
      if (
        event.key === "Tab" &&
        mobileOpen &&
        !document.querySelector("dialog[open]")
      ) {
        const links = sidebar.current?.querySelectorAll<HTMLAnchorElement>("a");
        if (links?.length) {
          const first = links[0];
          const last = links[links.length - 1];
          if (event.shiftKey && document.activeElement === first) {
            event.preventDefault();
            last?.focus();
          } else if (!event.shiftKey && document.activeElement === last) {
            event.preventDefault();
            first?.focus();
          }
        }
      }
      if (
        (event.ctrlKey || event.metaKey) &&
        !event.altKey &&
        !event.shiftKey &&
        event.key.toLowerCase() === "k" &&
        !document.querySelector("dialog[open]")
      ) {
        event.preventDefault();
        setPalette(true);
      }
      if (
        event.key === "Escape" &&
        mobileOpen &&
        !document.querySelector("dialog[open]")
      ) {
        setMobileOpen(false);
        menu.current?.focus();
      }
    }
    window.addEventListener("keydown", keyboard);
    return () => window.removeEventListener("keydown", keyboard);
  }, [mobileOpen]);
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
      if (sidebar.current?.classList.contains("mobile-open")) {
        requestAnimationFrame(() => document.getElementById("main")?.focus());
      }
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
  const groups = session.scoped
    ? navigation
        .map((group) => ({
          ...group,
          routes: group.routes.filter(({ href }) => href === "/contexts"),
        }))
        .filter(({ routes }) => routes.length)
    : navigation;
  const routes = groups.flatMap((group) => group.routes);
  const visible = session.scoped
    ? routes[0]
    : routes.find(({ href }) => path === href || path.startsWith(`${href}/`));
  const live = object(runtime.data?.latest);
  const pending = numeric(object(live.session).pending);
  const changed = () => setEpoch((value) => value + 1);
  const props = { path, epoch, session, changed };
  return (
    <div className={`workspace ${compact ? "compact-nav" : ""}`}>
      <aside
        id="workstation-sidebar"
        ref={sidebar}
        className={`sidebar ${mobileOpen ? "mobile-open" : ""}`}
      >
        <Link
          href={session.scoped ? "/contexts" : "/overview"}
          className="brand"
        >
          <img src={monogram} width="30" height="30" alt="" />
          <span>writwell.</span>
        </Link>
        <nav aria-label="Workstation navigation">
          {groups.map((group) => (
            <div className="nav-group" key={group.label}>
              <h2>{group.label}</h2>
              {group.routes.map(({ href, label, icon }) => (
                <Link
                  key={href}
                  href={href}
                  className="nav-item"
                  current={visible?.href === href}
                  label={label}
                >
                  <Icon name={icon} />
                  <span className="nav-label">{label}</span>
                  {href === "/approvals" &&
                    pending !== undefined &&
                    pending > 0 && (
                      <span className="pending-count" aria-hidden="true">
                        {pending}
                      </span>
                    )}
                </Link>
              ))}
            </div>
          ))}
        </nav>
        <div className="sidebar-footer">
          <span className="operator-label">
            {session.scoped ? "Scoped operator" : "Local operator"}
          </span>
          <button
            className="icon-button"
            type="button"
            aria-label={compact ? "Expand sidebar" : "Collapse sidebar"}
            title={compact ? "Expand sidebar" : "Collapse sidebar"}
            onClick={() => changeSidebar(!compact)}
          >
            <Icon name="sidebar" />
          </button>
        </div>
      </aside>
      {mobileOpen && (
        <button
          className="nav-scrim"
          type="button"
          aria-label="Close navigation"
          onClick={() => {
            setMobileOpen(false);
            menu.current?.focus();
          }}
        />
      )}
      <div className="desktop">
        <header className="topbar">
          <button
            ref={menu}
            className="icon-button mobile-toggle"
            type="button"
            aria-expanded={mobileOpen}
            aria-controls="workstation-sidebar"
            aria-label="Toggle navigation"
            onClick={() => setMobileOpen(!mobileOpen)}
          >
            <Icon name="menu" />
          </button>
          <div className="breadcrumb">
            <span>Workstation</span>
            <span aria-hidden="true">/</span>
            <strong>{visible?.label ?? "Unknown route"}</strong>
          </div>
          <button
            className="command-trigger"
            type="button"
            aria-label="Open command palette"
            aria-keyshortcuts="Control+K Meta+K"
            onClick={() => setPalette(true)}
          >
            <Icon name="search" />
            <span>Go to…</span>
            <kbd>{shortcut}</kbd>
          </button>
          <div className="account">
            <Badge
              value={
                session.scoped
                  ? "scoped session"
                  : runtime.error || stale
                    ? "stale"
                    : (runtime.data?.connection ?? "connecting")
              }
            />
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
            {visible?.href === "/overview" && (
              <Overview
                runtime={runtime.data}
                epoch={epoch}
                refresh={changed}
              />
            )}
            {visible?.href === "/sessions" && <Sessions {...props} />}
            {visible?.href === "/workflow" && <Workflow {...props} />}
            {visible?.href === "/contexts" && (
              <Contexts {...props} signedOut={signedOut} />
            )}
            {visible?.href === "/management" && <Management {...props} />}
            {visible?.href === "/contracts" && <Contracts {...props} />}
            {visible?.href === "/approvals" && <Approvals {...props} />}
            {visible?.href === "/evidence" && <Evidence {...props} />}
            {(visible?.href === "/replay" ||
              visible?.href === "/verification") && <Analysis {...props} />}
            {visible?.href === "/settings" && (
              <Settings
                {...props}
                expires={time(session.expires_at)}
                compact={compact}
                changeSidebar={changeSidebar}
                {...preferences}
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
      {palette && (
        <CommandPalette groups={groups} close={() => setPalette(false)} />
      )}
    </div>
  );
}
