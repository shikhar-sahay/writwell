# Managed configuration

Status: M8 architecture, implementation verification tracked in the live session.

The existing exclusive gateway owner remains the authority for one session and one optional workflow per database. M8 management is explicit opt-in. Legacy configurations retain their identity and signed history. A managed context starts closed, then an authenticated operator binds one admitted snapshot whose executable configuration, contract, policy references, tool bindings and limits match the trusted gateway configuration. Binding is permanent for the life of the context.

The default activation is separate from the bound snapshot. Each activation, including selection of a historical revision, uses the current registry revision and appends signed evidence. New contexts can be provisioned from an active selection under local owner control. Context databases are isolated administrative scopes. No context is rebound in place, and no budget, approval, or confidentiality state is copied or restored.

Stable server IDs exist independently of immutable revisions, executable paths, schema digests, and process generations. Local admission reads a trusted gateway configuration. The browser can inspect and validate previously admitted configuration, while process launch continues through the existing supervised catalog and dispatch paths. Actual pins are always checked when a governed process starts. Administrative disable applies to all revisions of that server in the owning authority. It invalidates outstanding grants and blocks new reservations and attempts under the same owner. Already attempted calls remain subject to conservative recovery.

Bounded storage retains historical revisions and fails closed when limits are reached. Immutable snapshot descriptors include typed policy and server revision commitments and runtime constraints. Signed management records bind revision order and selected snapshots. Raw environment values and executable launch arguments remain outside evidence and browser responses.
