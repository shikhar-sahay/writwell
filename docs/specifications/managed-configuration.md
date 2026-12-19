# Managed configuration

Implemented in M8. Verification and private package identities are recorded in the [engineering handoff](../engineering/handoffs/WW-M8-01.md).

The existing exclusive gateway owner remains the authority for one session and one optional workflow per database. M8 management is explicit opt-in. Legacy configurations retain their identity and signed history. A managed context starts closed, then an authenticated operator binds one admitted snapshot whose executable configuration, contract, policy references, tool bindings and limits match the trusted gateway configuration. Binding is permanent for the life of the context.

The default activation is separate from the bound snapshot. Each activation, including selection of a historical revision, uses the current registry revision and appends signed evidence. New contexts can be provisioned from an active selection under local owner control. Context databases are isolated administrative scopes. No context is rebound in place, and no budget, approval, or confidentiality state is copied or restored.

Stable server IDs exist independently of immutable revisions, executable paths, schema digests, and process generations. Local admission reads a trusted gateway configuration. The browser can inspect and validate previously admitted configuration, while process launch continues through the existing supervised catalog and dispatch paths. Actual pins are always checked when a governed process starts. Administrative disable applies to all revisions of that server in the owning authority. It invalidates outstanding grants and blocks new reservations and attempts under the same owner. Already attempted calls remain subject to conservative recovery.

Bounded storage retains historical revisions and fails closed when limits are reached. Immutable snapshot descriptors include typed policy and server revision commitments and runtime constraints. Signed management records bind revision order and selected snapshots. Raw environment values and executable launch arguments remain outside evidence and browser responses.

M10 adds typed [HTTP server revisions](streamable-http.md#trusted-upstream-admission) to the same registry. These bind an admitted endpoint, trust policy and schema. They preserve historical stdio revisions and current snapshot authority.

## Lifecycle and compatible activation

Read the registry revision before making a mutation. An admitted server revision remains immutable. Catalog validation marks that revision after complete discovery. A stable server starts disabled, can be enabled with a validated revision, and can move between enabled and disabled until retired. A successful disable or retirement increments its authorization epoch and expires outstanding approval grants in the owning context. A reservation admitted at an earlier epoch cannot pass its durable attempt check even if that server is enabled again. An attempt that has already committed may complete. Neither disable nor rollback claims to reverse effects.

Policy source is admitted using the existing strict contract compiler. Lifecycle status is distinct from its immutable source and compiled digest. Compatibility checks resolve every declared selector against admitted server/tool/action pins, including deny rules, and check transfer destinations against the compiled policy. Activation and rollback require validated, usable revisions; rollback additionally selects a previously active snapshot. Selection changes the future default. The current bound workflow, reservations, budget and confidentiality remain intact. Retired dependency history stays verifiable.

The process launch digest includes normalized trusted launch settings, the MCP protocol version and resource limits. A separate snapshot constraints commitment covers limits, durable approval lifetime, record capacity and workflow opt-in. Schema drift suppresses that server's routes until an operator resolves the mismatch. The gateway allocates a fresh generation range on each launch and reports an observation timestamp and the generation alongside the catalog. Generations bind prepared calls to the supervised process. They do not act as persistent dispatch authorization. Managed replacement uses a newly provisioned context or a stopped and restarted gateway with its exact original profile. Live revision switching inside an existing workflow is unsupported.

SQLite version 4 adds an authenticated registry head and three immutable revision inventories. The owner's compare-and-set transaction writes state, management evidence and any approval expiry together. Migration preserves existing contexts and receipt bytes. A managed context cannot be created by switching a legacy database's configuration flag. Recovery keeps uncertain execution without retrying it.

## Running the demonstration

From the source root, install the locked SDK and build the CLI. This uses three isolated synthetic processes and bounded temporary directories.

```text
pnpm --dir integration/mcp install --frozen-lockfile
cargo build --locked -p writwell-cli
node --test --test-concurrency=1 integration/mcp/management.test.mjs
```

For extracted-package acceptance set `WRITWELL_BINARY` to the package's absolute executable path. The installed binary runs in newly created isolated fixture directories. The test runner and pinned SDK fixtures live under `integration/mcp`.

Initialize a new durable, managed profile using `storage init --config gateway.json --capture-replay` and `operator --config gateway.json init`. Start the configured gateway through an MCP client. Use `operator --config gateway.json registry inspect` to read the revision, then follow these registry subcommands, using the returned revision and actual digests for every subsequent operation.

```text
server admit <server> <revision> [trusted-config]
server validate <server> <revision> [trusted-config]
server state <server> enabled <revision>
policy add <contract.yaml> <revision>
policy validate <policy-digest> <revision>
snapshot preview <gateway.json>
snapshot create <gateway.json> <revision>
snapshot activate <snapshot-digest> <revision>
snapshot bind <snapshot-digest> <revision>
```

Create and activate the configured workflow after binding. For a new profile, admit and validate its revisions and select its snapshot as the future default. Stop the source gateway, retain its database, then use `storage provision --config new.json --from gateway.json --capture-replay`. Initialize a distinct operator credential for the new context. Existing databases remain separately owned. Provisioning holds the source owner lock until completion and binds the target only after all preceding records commit. An interruption may leave an empty or partially enrolled target. Until binding commits, the target cannot create or dispatch a workflow.

Browser management uses exact loopback authentication, Origin and CSRF controls. It can validate observations already collected for an admitted live revision, compile a proposed policy and preview or commit selections. Read-only previews and comparisons never dispatch calls. A structural policy diff does not claim policy equivalence. Replay and finite checking remain offline.
