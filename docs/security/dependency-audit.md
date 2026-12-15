# Dependency and build supply chain

The first audit used RustSec cargo-audit 0.23.0, verifying the scanner archive against the published SHA-256 before execution. Its advisory database at `b5747e8b3a855e37e7667a550df07110e553de13` reported two serde_json findings. The integration pnpm 10.12.4 audit reported one high-severity Zod issue in the fixture workspace. The frontend scan reported zero advisories.

| Finding | Remediation and scope |
| --- | --- |
| RUSTSEC-2026-0649 and RUSTSEC-2026-0650 | Pinned the affected Rust dependency from 1.0.154 to 1.0.157 in `0337aa0`. The workspace's public JSON inputs use explicit byte and node bounds. [RawValue validation advisory](https://rustsec.org/advisories/RUSTSEC-2026-0649.html) · [Stack exhaustion advisory](https://rustsec.org/advisories/RUSTSEC-2026-0650.html) |
| GHSA-mrhx-c7xc-m3w5 | Updated integration-only Zod 4.4.3 to 4.6.6 in `0337aa0`. Reran the real fixture and pnpm audit. [Zod advisory](https://github.com/advisories/GHSA-mrhx-c7xc-m3w5) |
| Serde 1.0.229 family yanked | The refreshed 2026-12-15 database reported `serde`, `serde_core` and `serde_derive` as yanked. Updated the three lockfile entries to 1.0.230. |

The December 15 RustSec snapshot was `e38d1f9528843c0beafa140dfd9f646e74728dec` with 1,650 advisories. The refreshed pnpm scans reported zero advisories in 81 frontend and 28 integration dependencies. The post-update RustSec run reported zero advisories and zero warnings. The 29 exact Python test package releases returned no listed vulnerabilities or fully yanked release files in the PyPI JSON release metadata. Scanner results cover their published databases and input manifests. The Python interoperability dependencies are pinned test tools and remain outside candidate archives.

The candidate inventory records target-specific Cargo package license declarations and files plus notices for the React bundle and Vite. The candidate uses a locked build and selects only the CLI, workstation assets, synthetic examples and notices. The workspace lockfiles and reviewable CI jobs retain the full development dependency resolution. Redistribution and license obligations require owner review.

CI uses read-only repository permissions, commit-pinned actions, disabled persisted checkout credentials and caching opt-outs where applicable. Private candidate uploads occur on main pushes after platform checks, with a fourteen-day retention period. Read-only branch-protection lookup returned HTTP 404. No active ruleset was listed by the authenticated API. Branch administration was outside the authorized delivery.

## WW-RC-01 refresh

On December 15, 2026 IST the review fetched RustSec advisory snapshot `e38d1f9528843c0beafa140dfd9f646e74728dec` (December 15 00:45 UTC) into a fresh directory. cargo-audit 0.23.0 scanned 157 locked packages with 1,650 advisories, returning zero findings and warnings. pnpm 10.12.4 queried the current registry for 81 frontend and 28 integration dependency entries, returning zero advisories. The production lockfile retains serde_json 1.0.157 and Serde 1.0.230. The integration-only lockfile retains Zod 4.6.6. Individual PyPI JSON release checks covered all 29 Python fixture pins, including the platform-specific pin, with no listed advisories or fully yanked releases. These results are limited to the databases and package identities queried. [Evidence ledger](../release/review/evidence-ledger.md)
