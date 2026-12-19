# Execution recovery

A request can be recorded as rejected, pending approval, reserved, attempted, or terminal. Terminal outcomes cover observed successful results, tool errors, protocol errors, timeouts, disconnected or cancelled uncertainty, recovery uncertainty and a stop before send. The operator can list executions, inspect one record and inspect the session's used and remaining budget. The ledger exposes a reason for recovered records.

## Write-ahead dispatch

The authorization transaction commits the reservation, any approval consumption and `reserved` intent. The gateway verifies the current upstream binding and generation, then commits `attempted` with the same revision before its only upstream tool-call write path. Session termination blocks new reservations and attempts that have yet to commit. An already committed dispatch attempt can still have an effect and should be reconciled independently. The runtime reports an observed successful result only after validating and persisting that result's status. A failed outcome write yields an unknown-result error and the live gateway refuses further dispatch. Results and tool inputs are excluded from the default ledger.

At startup the gateway acquires exclusive ownership, validates the database and security identity, reestablishes upstream discovery and verifies schema pins. It then atomically classifies unfinished `reserved` and `attempted` entries as `recovered_unknown` with reason `unfinished_at_restart`. This work never sends a tool request, grants approval, resets the session or refunds accounted work. Pending approvals remain available until their own deadline or session inactivity.

Remote response loss is conservatively recorded through the same committed attempt path and preserves its accounting. Read [Streamable HTTP interruption semantics](streamable-http.md#persistence-interruption-and-bounds).

## Crash windows and tests

| Window | Durable boundary and budget | Possible effect and recovery | Verification |
| --- | --- | --- | --- |
| A. Before authorization | No reservation or budget use | No upstream effect. A later fresh request can be evaluated. | Kill real gateway at the before-reservation barrier. |
| B. During authorization | Uncommitted changes roll back together | No upstream effect. Existing pending or approved state remains as it was. | SQLite write contention and injected rollback inside the authorization transaction. |
| C. Reserved before dispatch | Committed reservation consumes one slot and any approval | The checkpoint fixture observes zero invocations. Recovery conservatively records unknown and never sends the request. | Kill real gateway after reservation and before attempt. |
| D. Sent before response | Attempt committed, budget charged | Upstream may already have acted. Recovery records unknown. | Hold upstream response after its independent invocation record, then kill the gateway. |
| E. Response observed before outcome commit | Reservation and attempt survive | A real side effect may be present. Recovery records unknown because the observed response never committed. | Kill real gateway after validation of the response and before the outcome commit. |
| F. During approval consumption | Either approval and reservation both roll back or both commit | A rolled-back grant remains approved. A committed grant remains consumed regardless of dispatch outcome. | Inject failure while inserting the consumed event, and kill at the successful reservation boundary. |
| G. During reconciliation | Uncommitted reconciliation rolls back; a committed update stays terminal | Reconciliation can safely run again without dispatch or refund. | Inject failure during the recovery transaction, then rerun and verify idempotence. |

The instrumented upstream files and counters are independent of Writwell diagnostics. Actual gateway termination tests use a separately built checkpoint binary. Production Writwell exposes no checkpoint options. Process termination does not establish what a separate upstream did before its connection closed. A recovered operation is never automatically retried. Exact previously reserved requests stay blocked for the life of the authorization session. There is no operator retry command. Inspect unknown records and reconcile any side effects with the upstream outside Writwell.

M4 commits an execution receipt in the same transaction as each attempt, observed classification or recovery classification. See [signed evidence](evidence.md).

See [durable authorization state](durable-authorization.md) and [approval authority](approval-authority.md).
