# 0008. Keep workstation access behind the gateway owner

The separate loopback HTTP process serves the frontend and holds browser sessions. It queries the existing mutually authenticated local operator socket and never opens SQLite. The gateway retains all mutations, policy evaluation and dispatch. There is one bound authorization session per initialized database. The workstation presents the active or terminal session and its history through that owner.

A fresh terminal launch issues a short-lived one-use bootstrap code. Browser sessions are scoped to the HTTP service and every runtime call still authenticates to the gateway over the M3 protocol. The workstation may run import-based offline analysis while the gateway is unavailable. The API validates exact Hosts and browser Origin, requires CSRF on authenticated mutations, enforces restrictive same-origin headers, and keeps browser sessions in memory. Same-user host access remains a privileged trust boundary.

The separate process lets the browser remain available through gateway restarts. It never launches upstream tools. The protected authority channel and signed state remain the sources of actual operational data.
