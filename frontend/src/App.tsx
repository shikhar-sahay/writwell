import monogram from "../../assets/brand/monogram-dark.svg";

export function App() {
  return (
    <div className="shell">
      <a className="skip-link" href="#main">
        Skip to main content
      </a>

      <header className="shell-header">
        <div className="wordmark">
          <img alt="" height="36" src={monogram} width="36" />
          <span>writwell.</span>
        </div>
        <span className="label">Operator workstation</span>
      </header>

      <main className="foundation" id="main" tabIndex={-1}>
        <div className="intro">
          <h1>Autonomy, duly authorized.</h1>
          <p className="description">
            A contract-driven security runtime in development for autonomous AI
            agents.
          </p>
        </div>

        <section aria-labelledby="milestone-title" className="milestone">
          <p className="label milestone-label">Current milestone · M3</p>
          <h2 id="milestone-title">Durable Authorization &amp; Recovery</h2>
          <p>
            The MCP 2026-07-28 gateway persists authorization and execution
            state. Review approvals and recovered outcomes in the operator CLI.
          </p>
        </section>
      </main>

      <footer className="shell-footer">
        <span>Define. Enforce. Verify.</span>
      </footer>
    </div>
  );
}
