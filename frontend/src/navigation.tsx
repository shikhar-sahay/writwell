import { type KeyboardEvent, useEffect, useId, useState } from "react";
import { go, useModal } from "./ui";

const paths = {
  overview: "M3 3h6v6H3zM11 3h6v6h-6zM3 11h6v6H3zM11 11h6v6h-6z",
  sessions: "M3 4h14M3 10h14M3 16h14M5 2v4m9 2v4m-6 2v4",
  contexts: "M4 4h12v12H4zM7 7h6v6H7z",
  workflow: "M4 3v10a3 3 0 0 0 3 3h8m-3-3 3 3-3 3M4 7h11m-3-3 3 3-3 3",
  approvals: "M3 5h14v10H3zM3 10h4l1 2h4l1-2h4",
  evidence: "M5 2h7l4 4v12H5zm7 0v5h4M8 10h5m-5 3h5",
  contracts: "M7 4 3 10l4 6m6-12 4 6-4 6m-2-13-2 14",
  management: "M3 4h14v5H3zm0 7h14v5H3zM6 6.5h.01M6 13.5h.01",
  replay: "M15 6a6 6 0 1 0 0 8m0-11v4h-4m-2 0v5l3-1",
  verification: "M3 6h14M3 14h14M7 3v6m6 2v6",
  settings:
    "M10 2v3m0 10v3M2 10h3m10 0h3M4.3 4.3l2.1 2.1m7.2 7.2 2.1 2.1M15.7 4.3l-2.1 2.1m-7.2 7.2-2.1 2.1M14 10a4 4 0 1 1-8 0 4 4 0 0 1 8 0Z",
  search: "M13.5 13.5 17 17m-2-8a6 6 0 1 1-12 0 6 6 0 0 1 12 0Z",
  sidebar: "M3 4h14v12H3zm5 0v12",
  arrow: "M4 10h12m-5-5 5 5-5 5",
  menu: "M3 5h14M3 10h14M3 15h14",
  close: "m5 5 10 10M15 5 5 15",
} as const;

export function Icon({ name }: { name: keyof typeof paths }) {
  return (
    <svg
      className="icon"
      viewBox="0 0 20 20"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={paths[name]} />
    </svg>
  );
}

type Destination = { href: string; label: string; icon: keyof typeof paths };
type Group = { label: string; routes: Destination[] };
export const navigation: Group[] = [
  {
    label: "Operations",
    routes: [
      { href: "/overview", label: "Overview", icon: "overview" },
      { href: "/sessions", label: "Live Sessions", icon: "sessions" },
      { href: "/contexts", label: "Authorization contexts", icon: "contexts" },
      { href: "/workflow", label: "Workflow", icon: "workflow" },
    ],
  },
  {
    label: "Authority",
    routes: [
      { href: "/approvals", label: "Approvals", icon: "approvals" },
      { href: "/contracts", label: "Contracts", icon: "contracts" },
      { href: "/management", label: "Management", icon: "management" },
    ],
  },
  {
    label: "Investigation",
    routes: [
      { href: "/evidence", label: "Evidence", icon: "evidence" },
      { href: "/replay", label: "Replay Lab", icon: "replay" },
      { href: "/verification", label: "Verification", icon: "verification" },
    ],
  },
  {
    label: "Preferences",
    routes: [{ href: "/settings", label: "Settings", icon: "settings" }],
  },
];

export const shortcut =
  typeof navigator !== "undefined" && /mac/i.test(navigator.platform)
    ? "⌘ K"
    : "Ctrl K";

export function CommandPalette({
  groups,
  close,
}: {
  groups: Group[];
  close: () => void;
}) {
  const dialog = useModal();
  const id = useId();
  const [query, setQuery] = useState("");
  const [selected, select] = useState(0);
  const filtered = groups.map((group) => ({
    ...group,
    routes: group.routes.filter((route) =>
      `${route.label} ${group.label}`
        .toLowerCase()
        .includes(query.trim().toLowerCase()),
    ),
  }));
  const matches = filtered.flatMap((group) => group.routes);
  const active = matches[selected];
  const activeHref = active?.href;
  useEffect(() => {
    if (activeHref)
      document
        .getElementById(`${id}${activeHref}`)
        ?.scrollIntoView({ block: "nearest" });
  }, [id, activeHref]);
  function open(href: string) {
    close();
    const different = window.location.pathname !== href;
    go(href);
    if (different)
      requestAnimationFrame(() => document.getElementById("main")?.focus());
  }
  function keyboard(event: KeyboardEvent) {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const delta = event.key === "ArrowDown" ? 1 : -1;
      if (matches.length)
        select((selected + delta + matches.length) % matches.length);
    } else if (
      event.key === "Enter" &&
      event.target instanceof HTMLInputElement &&
      active
    ) {
      event.preventDefault();
      open(active.href);
    }
  }
  return (
    <dialog
      ref={dialog}
      className="command-palette"
      aria-labelledby={id}
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
      onKeyDown={keyboard}
    >
      <h2 id={id} className="sr-only">
        Command palette
      </h2>
      <div className="command-input">
        <Icon name="search" />
        <input
          aria-label="Search workspaces"
          placeholder="Go to a workspace…"
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
            select(0);
          }}
        />
        <button
          className="icon-button"
          type="button"
          aria-label="Close command palette"
          onClick={close}
        >
          <Icon name="close" />
        </button>
      </div>
      <span className="sr-only" aria-live="polite">
        {active?.label ?? ""}
      </span>
      <div className="command-results">
        {filtered
          .filter((group) => group.routes.length)
          .map((group) => (
            <section aria-label={group.label} key={group.label}>
              <h3>{group.label}</h3>
              {group.routes.map((route) => (
                <button
                  key={route.href}
                  id={`${id}${route.href}`}
                  className="command-item"
                  type="button"
                  aria-current={
                    active?.href === route.href ? "true" : undefined
                  }
                  onFocus={() => select(matches.indexOf(route))}
                  onClick={() => open(route.href)}
                >
                  <Icon name={route.icon} /> {route.label}
                  <Icon name="arrow" />
                </button>
              ))}
            </section>
          ))}
        {!active && <p role="status">No matching workspaces.</p>}
      </div>
      <footer className="command-footer">
        <span>
          <kbd>↑</kbd> <kbd>↓</kbd> Move
        </span>
        <span>
          <kbd>Enter</kbd> Open
        </span>
        <span>
          <kbd>Esc</kbd> Close
        </span>
      </footer>
    </dialog>
  );
}
