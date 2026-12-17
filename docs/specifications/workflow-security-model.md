# Workflow security model

The engineering handoff records the verified M7 scope and delivery status.

A workflow is a single operator-configured identity bound to the immutable gateway configuration, one SQLite owner and exactly one existing authorization session. The configuration commitment includes the contract, upstream identities, executable enrollments, schema pins, resource mapping and trusted confidentiality classifications. Provision a new isolated database for a workflow. Existing state migrates without acquiring a workflow identity. An operator credential authorizes lifecycle changes through the existing local control channel.

An MCP client cannot select a workflow or session. The gateway configuration selects both for the process. No additional tool arguments or MCP metadata convey authority. Separate workflows require separately provisioned configurations and private state. Copying a secret outside the mediated path or manually carrying it into another isolated workflow is outside this model. The owner controls admission and isolation.

The existing reservation transaction is the single budget and confidentiality authority. The workflow gate applies before evaluation and to the later attempt commit. Operations across configured upstreams use the same state and permit path. The runtime already supervises up to eight pinned upstreams and serializes MCP requests through one owner. Authenticated control operations can race with request processing. Both transitions and requests use the owner transaction boundary.

Labels originate in trusted binding metadata and the existing session evaluator. A reservation raises the durable confidentiality level monotonically, including when the eventual outcome is unknown. Transfers require destination clearance for the effective accumulated label. Declassification and workflow reuse are outside M7. Budget is measured in reservations and never refunded for an unknown, failed or stopped attempt. Pending requests and denials do not charge. A termination prevents new attempts after commit and cannot undo an attempt already committed.

See [durable authorization](durable-authorization.md), [gateway configuration](gateway-configuration.md) and the [threat model](../security/threat-model.md).

## Managed workflow binding

An opted-in workflow requires a matching bound configuration before creation. The bound policy and trusted server revisions remain pinned through future default changes. A local server disable narrows new authority while preserving audit history and already consumed accounting. See [managed configuration](managed-configuration.md).
