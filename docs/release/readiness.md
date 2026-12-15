# WW-M6-01 release readiness

Local verification covers the production-boundary regression suite, a Windows candidate installation, the packaged Chromium workflow, independent Python MCP interoperability and optimized benchmarks. The candidate contains the CLI, workstation assets, examples, an integrity manifest and dependency notices. Independent digest and trusted repository identity remain the inputs for package verification.

The remaining acceptance items are tracked in the [M6 acceptance matrix](../engineering/m6-acceptance.md). The technical verdict depends on Windows and Linux package acceptance and final hosted checks. Public authorization is reserved for the owner.

## Owner checklist

- Choose a project license and review dependency notice and redistribution obligations.
- Clear the product name and visual identity in the intended jurisdictions and distribution channels.
- Decide supported platforms, release artifact retention, provenance policy and who may approve publication.
- Select CI and branch rules, independent review expectations and signing or publication credentials.
- Approve the exact commit, workflow run and artifact digests before tagging or publishing.

A future publication can start from the verified candidate commit, reproduce private archives on supported runners, verify the published digest and provenance policy, review the intended distribution notices and only then create an approved release or registry entry. See the [claims matrix](../security/claims.md), [dependencies](../security/dependency-audit.md) and [installation](install.md).
