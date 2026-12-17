# Workflow lifecycle

Set `"workflow": "reviewed-workflow"` at the top level of a trusted gateway configuration, before initializing its dedicated database. This opts the whole gateway connection into one workflow and one configured session. The same policy, upstream pins, operator credential authority and absolute session lifetime apply throughout. A workflow identifier follows the typed identifier grammar. Existing configurations omit the field and keep their previous serialized security commitment.

| Current state | Operator action | Next state |
| --- | --- | --- |
| Configured | Create | Created |
| Created | Activate | Active |
| Active | Pause | Paused |
| Paused | Resume | Active |
| Created, active or paused | Terminate | Terminated |

On trusted time reaching the session's expiry, a configured, created, active or paused workflow becomes expired. Terminated and expired states are final. Before activation, during pause and in the terminal states, new governed requests are rejected. Lifecycle revision starts at zero and increments transactionally. A stale or unrelated ID and revision are rejected.

Use `writwell operator --config gateway.json workflows inspect` and take the exact ID and revision from `workflow`. Run `workflows create <id> <revision>`, then inspect again before `activate`. The complementary commands are `pause`, `resume` and `terminate <id> <revision> --confirm-termination`. In the workstation, use Workflow and type the displayed phrase for termination. Pause and termination invalidate pending and approved unconsumed grants. Cancellation of already committed upstream attempts is outside lifecycle control.

SQLite schema v3 adds a strict workflow table and migration entry. Opening a compatible v2 database verifies its previous schema and migrates transactionally under the same exclusive owner lock. It leaves that database in standalone mode and preserves signed bytes and key identity. New enrollment requires a newly initialized workflow database. See [security model](workflow-security-model.md) and [evidence](workflow-evidence.md).
