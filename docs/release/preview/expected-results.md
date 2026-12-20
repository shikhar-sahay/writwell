# Synthetic result reference v1

This reference applies to the frozen M11 bundled doctor, smoke and tour. Use observed report statuses and comparisons as the criteria. Counts, identifiers, time and evidence sequence numbers depend on the candidate and fixture history. The rehearsal handoff records observed values for the exact tested archives.

| First-time question | What to observe or explain |
| --- | --- |
| What does Writwell protect? | The guided fixture uses the supported MCP 2026-07-28 stdio tools subset and enforces the active contract before dispatch. The frozen product also supports the documented Streamable HTTP tools subset. |
| Where does coverage end? | Direct access to tools, other applications, the host, remote effects and the behavior of malicious trusted components are outside mediation. |
| Which operations are governed? | The request must match the configured server, tool, action, arguments and resource constraints. Context such as confidentiality and durable budget also matters. |
| How is the contract selected? | The bundled fixture generated `gateway.json` with its pinned tool binding and `demo.yaml`. **Contracts → Active contract** shows that source and identity. Leave the fixture unchanged. |
| Why was a request denied? | Read the status and reason in the request ledger. The fixture demonstrates an explicit denial, insufficient destination clearance and a used-up budget. A denied request adds zero upstream invocations. |
| When is approval needed? | The fixture's contract requires approval for one exact request on `approval.txt`. A request can also be denied for a separate policy reason. |
| Why does approval leave the effect count unchanged? | The operator grants permission. Only the client dispatch path can submit an operation for authorization and execution. |
| What makes resubmission exact? | The runner resubmits the same session-bound tool and arguments. A changed request needs its own decision. A consumed grant cannot yield a second effect. |
| What happens on restart? | The dispatch budget remains charged and consumed approvals persist. |
| What does unknown mean? | An attempt may have had an effect before durable outcome recording. Inspect the ledger and the synthetic fixture independently. Recovery does not retry the operation automatically. |
| What does a signed receipt establish? | Verification with the separately trusted key authenticates the recorded assertion and validates chain links. |
| What remains outside a receipt? | Physical side effects, the trustworthiness of a compromised signer and coverage beyond an independent checkpoint need other evidence. |
| How is a trusted checkpoint established? | Retain key and checkpoint through the agreed independent trust path. In this local fixture you control the signer and use the separately supplied local key and checkpoint files. A shorter valid prefix should report incomplete coverage against the later checkpoint. |
| What is baseline replay? | It recomputes recorded policy decisions with the original policy and available authenticated trace metadata. Look for a matching decision result. |
| What is hypothetical replay? | The alternative policy recomputes decisions and may diverge. The recorded execution remains separate. A hypothetical continuation performs no tool call. |
| What is a bounded counterexample? | A concrete sequence in the declared finite scenario violates the chosen modeled invariant. Reproduction checks that sequence. |
| What does inconclusive mean? | A time, state, transition or other exploration limit left work unfinished. Even a completed bounded search speaks only about its declared model and scope. |
| What enters local diagnostics? | Selected synthetic observations, status, counts, candidate identity and allowlisted categories. Keep raw trace files, terminal output, private keys and credentials local. |
| How do I verify a candidate independently? | Start with the expected digest, commit and verifier from a trusted channel separate from the archive. Verify the inner archive and registry offline. CI records and signing assurance have separate outputs. |
| How do I remove the state? | Check the smoke or tour cleanup status, then run interactive cleanup for each separately retained setup or diagnostic workspace. Verify those exact paths are gone. Remove the extracted files and allowed reports according to the agreed retention policy. |

The smoke exercises the wrong-key and altered-signature rejection paths and a resource-limited check. Its independent upstream count should stay unchanged from before to after offline analysis. Treat any violation of those conditions as a stop signal. [Session guide](evaluator-session.md) · [Supported security claims](../../security/claims.md) · [Support playbook](support-playbook.md)

## Defensive evaluation checklist

Check the expected observations using the bundled synthetic scenario. Record **observed**, **internal evidence only**, or **unobserved**, with the applicable local report. The guided task exercises the package and the documented model. An owner-authorized source review can assess additional properties separately.

| Property | Evidence for WW-EVAL-01 |
| --- | --- |
| Default deny and explicit authorization | Observe a real allowed write and explicit denial with zero denied effects. Default deny can be checked offline against an unlisted synthetic resource through the documented contract evaluator. |
| Approval binding and budget | Observe pending, exact resubmission and consumed grant. The smoke exercises substitution, reuse and budget exhaustion. |
| Confidentiality | Observe the synthetic transfer restriction and no transfer effect. Trusted binding labels are inputs to the decision. |
| Scoped operator authority, targeted revocation and configuration integrity | The core fixture uses the owner. These properties have separate M11 browser, maintenance and interoperability acceptance. Ask for authorized deeper review before extending an independent claim to deployment identity or revocation races. |
| Durable restart and uncertainty | Observe charged accounting, the fixture effect before disconnection, the unknown outcome and zero recovery redispatch. |
| Evidence integrity and checkpointing | Verify anchored coverage with the separately trusted key and checkpoint. Observe the smoke's wrong-key, modified-receipt and incomplete-coverage controls. |
| Offline analysis isolation | Compare recorded and alternative decisions and count the fixture's upstream effects before and after the offline commands. A finite result speaks only about its model and bounds. |
| Diagnostic redaction | Review the shareable JSON and Markdown and keep raw inputs local. Engineering coverage includes malformed fields and canaries. Any observed leak is a stop condition. |

For the offline default-deny check, run this from the retained analysis directory with the verified CLI path. Expect exit 4 with verdict `deny` and reason `default_deny`. The synthetic resource is intentionally absent from the contract.

```text
<writwell> contract evaluate demo.yaml --server fixture --tool write_file --action write --resource unlisted.txt --session review-session --request default-check --classification public --at 1700000000 --json
```

A deeper source review could examine the SQLite transaction boundary, authorization input trust, scoped principal checks, TLS and generation binding, receipt encoding and checkpoint verifier, and bounds. The package exercise leaves host-wide enforcement, OS sandboxing, arbitrary external effects and production-scale validation outside its claims. [Threat model](../../security/threat-model.md)
