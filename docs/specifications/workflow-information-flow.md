# Workflow budget and information flow

A workflow and its one associated session share one reservation counter and one monotonic confidentiality label. The transaction charges one unit for each first committed reservation, whether the upstream eventually succeeds, fails, stops before send, or is recovered as unknown. Denials and pending approvals are free. An exact approval resubmission consumes that grant and reserves one unit in the same commit.

The authorization evaluator uses max(accumulated label, configured operation label) to check destination clearance. A reservation raises the session label to the maximum of its old value and the operation label. This happens before dispatch. The label persists across process restarts and pause/resume. Independent configured tools share it. A public transfer can pass before a confidential operation and be refused afterwards under the same pinned policies. No label change is accepted from MCP attributes or results.

The workstation links the first committed confidential or restricted reservation to its session record. Recent requests show the policy reason and observable ledger outcome. This identifies a workflow-level influence and its subsequent policy decision. Exact provenance of bytes and effects requires independent evidence. The integrated synthetic test uses an independently counted vault and writer with file-effect witnesses.

See [security model](workflow-security-model.md) and [MCP integration](mcp-integration.md).

## Multiple managed contexts

M9 retains labels on the durable parent session across workflow termination
and replacement. Its single gateway owner also uses its highest seen
classification when checking a mediated transfer from any enrolled session.
This prevents the alternate context from clearing that shared transfer
boundary. Shared upstream application state, external agent memory and direct
tool access remain outside the model. See [multi-context accounting](multi-context-authority.md#accounting-and-revocation).
