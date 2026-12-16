# WW-RC-01 release assurance

Internal engineering self-review of the Writwell M6 private candidate, executed December 15, 2026 IST.

The authenticated M6 run succeeded on the expected commit with eleven jobs. Both original Windows and Linux archives matched their previously recorded SHA-256 digests and embedded manifests. The fresh Windows package demonstration reconfirmed the real allowed, denied, approved, recovered and offline paths. The original candidates missed five Cargo license notices. The release builder was corrected and locally verified with a fresh Windows package. Owner approval and remaining distribution, provenance, naming and licensing decisions are required before publication.

| Area | Review record |
| --- | --- |
| Evidence and findings | [Claim ledger](evidence-ledger.md) · [Security review](security-review.md) |
| Distribution trust | [Artifact assurance](artifact-assurance.md) · [Rebuild assessment](reproducibility.md) · [Redistribution](redistribution.md) |
| Measurements and landscape | [Benchmark review](benchmark-review.md) · [Technical landscape](landscape.md) · [Positioning](positioning.md) |
| Owner decisions | [Name review](naming-review.md) · [License options](license-options.md) · [Publication options](publication-options.md) · [Decision register](owner-decisions.md) |
| Publication preparation | [Maintenance and disclosure](maintenance-disclosure.md) · [Checklist](release-checklist.md) · [Unpublished notes](release-notes-draft.md) · [Reviewer guide](external-review-guide.md) |
| Status | [Readiness scorecard](final-verdict.md) · [Handoff](../../engineering/handoffs/WW-RC-01.md) |

The [WW-PREVIEW-01 toolkit handoff](../../engineering/handoffs/WW-PREVIEW-01.md) records engineering-package verification separately from the frozen WW-RC-01 evidence.
