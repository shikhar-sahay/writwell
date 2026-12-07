# Workstation security boundary

The workstation binds only to IPv4 `127.0.0.1` and validates the numeric Host and port. Browser requests use the same origin. Mutations require the exact Origin and an independent CSRF proof. Cross-origin API and event-stream requests are rejected. Responses use restrictive Content Security Policy, frame denial, nosniff, no-referrer and no-store headers. The application uses local assets.

OS-random pairing codes are single-use, short-lived and absent from URLs. Read the code in the trusted launch terminal. The session cookie is HttpOnly, SameSite=Strict and scoped to the API path. Numeric loopback uses local HTTP without HTTPS or the Secure cookie flag. The browser persists no authentication credential. The same user and local administrators remain trusted to protect the host and terminal.

The workstation never opens SQLite. Runtime operations must authenticate on the existing local protocol. The gateway remains authoritative for challenge lifecycle, session revision, evidence transactions and dispatch. A UI review retains the exact binding and revision it displayed, even while live state refreshes. The raw operator credential and evidence signing material stay outside browser responses.

Imported and live metadata render as text. Static paths resolve to fixed application routes or preloaded files in the operator-selected asset directory. Downloads use fixed filenames. Resource labels, argument names and opaque commitments can reveal information. See the [threat model](threat-model.md) and [API limits](../specifications/operator-api.md).
