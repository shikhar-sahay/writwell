# Candidate registry and offline trust

Use the registry from a trusted repository checkout or obtain its exact bytes through a separate trusted channel. Run the verifier from that trusted checkout before opening scripts in the archive. A checksum or registry delivered with an untrusted archive cannot establish its identity independently.

```text
python scripts/candidate_registry.py list
python scripts/candidate_registry.py --json inspect rc02-windows
python scripts/candidate_registry.py --json verify preview01-windows <archive>
python scripts/candidate_registry.py --json compare <archive-a> <archive-b> --left-sha256 <trusted-a> --right-sha256 <trusted-b>
```

Supply `--registry <trusted-file>` before the command to use a different registry. Successful operations exit 0. Verification or I/O failure exits 1, invalid command syntax exits 2. Output mode applies to the full command, including errors. Verification is local, opens no package processes and performs no extraction. The [candidate installer](../packaging.md) can extract after verification when requested explicitly.

## Candidate selection

| Candidate IDs | Source | Tool compatibility | Engineering role |
| --- | --- | --- | --- |
| `rc02-windows`, `rc02-ubuntu` | `40cd623695e8f3a7c3bb2cbad84549a7134fa4a9` | Original bundled demo | Frozen reviewed archives |
| `preview01-windows`, `preview01-ubuntu` | `f99e5975dd39075605411f84b7462ea93fd2d348` | Preview doctor, smoke, tour, resume and cleanup | Historical engineering verification |
| `preview02-<platform>-<commit-prefix>` | `dc5f16ef98437d2f08d112de2ab568b99ec32dca` | Preview toolkit plus diagnostics and local triage | Prior engineering verification |
| `preview03-<platform>-764d2ca17bd7` | `764d2ca17bd7ff376c9006f703d82974c5577ab0` | Preview toolkit and browser-compatible workstation startup | Current engineering recommendation |

Read the [historical registry](candidates.json) for exact archive and manifest digests, CI identities, supported platforms and recorded verification dates. The optional `record` command verifies the archive and writes a separate `<archive>.registry.json`; the archive stays unchanged. Current CI creates and checks engineering packages on the runner and logs their verified identities without uploading the files. Retain any independently verified registry snapshot needed for future comparisons. Hosted job status and provenance require separate checks. [Actions artifact visibility](artifact-visibility.md)

Supersession links are ordered, same-platform references that record an engineering reason. A successor can supersede preview tooling while the older reviewed binary stays frozen. Retain rejected and superseded records and their original digests. The schema accepts those engineering dispositions. It has no distribution-approval field. The [owner decision record](authorization.md) owns cohort authorization.

## Independent trust outputs

| Output | What it establishes |
| --- | --- |
| Integrity | Content SHA-256 matches the expected digest. |
| Manifest | Schema, exact path set, native format and architecture, embedded commit, per-file hashes and referenced notice files passed checks. |
| CI provenance | Registry records the claimed repository, workflow, run and attempt, or has no CI record. Independently cross-check the workflow and expected inner digest. |
| Signed attestation | Unavailable for the verified packages. The offline verifier has no trusted signed claims to validate here. |
| Independent rebuild | Unestablished. The separate comparison reports exact differences without altering either archive. |
| Distribution | Requires separate owner consent for the exact candidate and scope. |

The private repositoryâ€™s existing credentials did not establish GitHub Enterprise Cloud eligibility. An authenticated subject-attestation lookup returned HTTP 404, which does not distinguish absence, permissions and plan support. If authorized Enterprise Cloud support becomes available, require a digest-bound attestation and independently validate the issuer, expected repository and workflow. [GitHub artifact-attestation eligibility](https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations)

The verifier bounds compressed input and expanded inventory to 128 MiB each, entries to 1,024, the ZIP directory and JSON inputs independently, and JSON nesting to 32. It accepts the builderâ€™s regular-file ZIP and USTAR forms. Its checks reject ambiguous paths, unsafe entry types, manifest disagreement and missing notice files. Notice presence is a package check. Legal clearance for distribution remains an owner decision.

A comparison shows all file differences, archive and manifest digests, raw executable SHA-256, workstation equality, build metadata fields and observed Windows PE COFF timestamps. A timestamp difference does not explain all native byte differences. Build identity includes the source commit, while the archive digest distinguishes builds of that source. No native differences are normalized by the comparison.

The [current verified registry](ww-preview-03-verified.json) preserves six historical records and identifies both current platform archives. Use `verify <id> <archive> --commit <expected-source>` to require that an independently supplied source matches the selected record before reading the archive. The [evaluator start guide](evaluator-start.md) selects the proposed engineering records and shows verification with staged trusted files and no developer checkout. Consult the [owner decision](launch-decision.md) before any external use.

[M7 engineering packages](ww-m7-01-verified.json) add opt-in workflow mode and SQLite schema v3. Historical preview candidates do not verify M7 workflow event kinds. Keep baseline package identities and owner authorization separate.

The [verified M8 registry](ww-m8-01-verified.json) adds exact-source Windows and Ubuntu packages and preserves earlier candidate records. Its entries are engineering-only, and the [owner authorization form](authorization.md) remains on HOLD.

## M9 verified engineering archives

The [commit-bound M9 registry](ww-m9-01-verified.json) preserves historical
identities and records the independently verified Windows and Ubuntu archive
and manifest digests. Both packages remain engineering-only. The
[owner authorization](authorization.md) remains HOLD.

## M10 verified engineering archives

The [M10 registry](ww-m10-01-verified.json) preserves historical entries and identifies the independently checked Windows and Ubuntu archives for `48c950c90aabd3456018aac5c086aeb464768fb2`. The [handoff](../../engineering/handoffs/WW-M10-01.md#private-artifacts) records the producer jobs, wrapper checks, native archive and manifest digests, and private container acceptance. M10 supports the MCP 2026-07-28 tool subset across stdio and Streamable HTTP with authenticated IPv4-loopback ingress. The packages remain engineering-only, and the [owner authorization](authorization.md) stays on HOLD.

## WW-OWNER-01 engineering snapshot

The [WW-OWNER-01 snapshot](ww-owner-01-engineering.json) separates the owner-local Windows archive from the two ephemeral CI archives on the same implementation commit. The [handoff](../../engineering/handoffs/WW-OWNER-01.md#hosted-package-evidence) records the producing jobs and verification outcomes. All three identities are engineering-only. CI hosts the acceptance metadata.

## M11 verified engineering archives

The [commit-bound registry](ww-m11-01-verified.json) records both independent Windows and Ubuntu archives for `f661e41df739d17ca876fdd0ff0af87cea8ee1cb`. It retains the earlier M11 pairs as superseded and preserves all previous records. The [handoff](../../engineering/handoffs/WW-M11-01.md#verified-native-candidates) records producer jobs, wrapper hashes, manifests and packaged checks. The [evaluation decision](m11-evaluation-decision.md) remains HOLD.
