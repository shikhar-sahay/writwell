# 0009 Managed configuration ownership

Status: Accepted for M8.

A gateway owns one SQLite session and one optional workflow. Rebinding an existing context would make it difficult to attribute approvals and attempted calls to the correct policy and process. Adding another store would also create a second commit authority.

Use the SQLite owner to serialize management, binding and operational decisions and to append evidence atomically. Pin one context to one immutable snapshot. Activation and rollback set the default for separate, explicitly provisioned contexts. Current privileges can only be restricted administratively. Managed stable server identifiers have separate revision and process identities. Revoke pending grants and advance the stable server epoch when authority is reduced.

The gateway remains the only dispatch writer and continues to supervise trusted executable configuration. Process replacement requires an explicit restart or provisioning step. Existing histories stay independently verifiable, and separate gateway databases have separate administrative scopes. See [managed configuration](../../specifications/managed-configuration.md).
