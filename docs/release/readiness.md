# WW-M6-01 release readiness

Local verification covers the production-boundary regression suite, a Windows candidate installation, the packaged Chromium workflow, independent Python MCP interoperability and optimized benchmarks. The candidate contains the CLI, workstation assets, examples, an integrity manifest and dependency notices. Independent digest and trusted repository identity remain the inputs for package verification.

Windows and Linux hosted package smoke and browser acceptance passed. The final synchronized main commit must pass its own hosted matrix to clear technical delivery. Public authorization is reserved for the owner. [Acceptance matrix](../engineering/m6-acceptance.md) Â· [Exact main workflow history](https://github.com/shikhar-sahay/writwell/actions/workflows/ci.yml?query=branch%3Amain)

## Release assurance review

WW-RC-01 independently rechecked the original artifact bytes and selected runtime guarantees, identified an upstream notice gap in the original archives and documented the remaining decisions. See the [review index](review/README.md) and [readiness scorecard](review/final-verdict.md).

## Initial release feature freeze

The [scope and deployment boundaries](initial-scope.md) classify the planned initial release. The [M11 handoff](../engineering/handoffs/WW-M11-01.md) records verified operational hardening, exact package acceptance and the feature freeze. The [evaluation decision](preview/m11-evaluation-decision.md) records the exact engineering candidate for explicit owner consideration. The next release decisions concern concrete evaluation findings, artifact trust, legal readiness and the approved publication channel.

## Owner checklist

- Choose a project license and review dependency notice and redistribution obligations.
- Clear the product name and visual identity in the intended jurisdictions and distribution channels.
- Decide supported platforms, release artifact retention, provenance policy and who may approve publication.
- Select CI and branch rules, independent review expectations and signing or publication credentials.
- Approve the exact commit, workflow run and artifact digests before tagging or publishing.

A future publication can start from the verified candidate commit, reproduce private archives on supported runners, verify the published digest and provenance policy, review the intended distribution notices and only then create an approved release or registry entry. See the [claims matrix](../security/claims.md), [dependencies](../security/dependency-audit.md) and [installation](install.md).

## Preview operations

The [candidate registry](preview/candidates.md) separates archive verification, hosted CI evidence, signed provenance, independent rebuilds and owner authorization. [Local diagnostics](preview/diagnostics.md) and [triage](preview/triage.md) support synthetic evaluation without opening external collection. The [verified WW-PREVIEW-02 registry snapshot](preview/ww-preview-02-verified.json) records the Windows and Ubuntu engineering archives. The [handoff](../engineering/handoffs/WW-PREVIEW-02.md) records the exact successful implementation workflow. The owner decision remains HOLD.

## Proposed first cohort

The [WW-PREVIEW-03 decision package](preview/launch-decision.md) recommends the [verified WW-PREVIEW-03 engineering candidate](preview/ww-preview-03-verified.json) for consideration. Both exact packages passed clean-extraction acceptance. The [rehearsal evidence](../engineering/handoffs/WW-PREVIEW-03.md) and [prospective runbook](preview/distribution-runbook.md) are separate from recipient authorization. Legal readiness, provenance acceptance and the owner distribution decision remain open.

## M8 engineering candidate

Managed configuration adds a new set of private engineering artifacts. The exact Windows and Ubuntu packages passed acceptance and archive verification. See [WW-M8-01](../engineering/handoffs/WW-M8-01.md). Historical binary identities and the [owner authorization HOLD](preview/authorization.md) are unchanged.

## M9 technical engineering readiness

The final [M9 handoff](../engineering/handoffs/WW-M9-01.md) records exact
Windows and Ubuntu extracted acceptance, authenticated CI and the two
verified private engineering archives. The role and evidence model includes
a local host trust boundary. Signed build attestation and independent native
reproducibility remain unestablished. Recipient distribution remains under
the [owner authorization record](preview/authorization.md).
