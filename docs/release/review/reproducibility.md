# Bounded reproducibility assessment

The baseline builds use Rust 1.100.1, Node 22.17.0, pnpm 10.12.4 and Python 3.13.5. Two independent local output trees are populated with `git archive --format=zip` for commit `54f1ddb86583d5ca7a1e4b8d4a0c6577369a0eb9`. Each tree gets its own Cargo target and frozen frontend installation. They use the same machine, local dependency caches and pinned lockfiles. This controls the input revision and tool versions while varying the source directory and build time. The original hosted Windows and Linux archives are retained separately.

The candidate packager sorts entries and normalizes ZIP and tar.gz member attributes, entry ordering and gzip timestamp. Fixed archive inputs and stable envelope normalization can establish repeatable packaging without establishing repeatable executable bytes. The historical M6 records demonstrated repackaging the same inputs. Artifact integrity, reproducibility and attested build provenance require different evidence. [M6 handoff](../../engineering/handoffs/WW-M6-01.md) · [Artifact assurance](artifact-assurance.md)

## Observations

Both builds used `cargo build --offline --locked --release -p writwell-cli`, followed by `pnpm.cmd --dir frontend install --frozen-lockfile --offline` and `pnpm.cmd --dir frontend build`. Rust builds took 15m 05s and 13m 04s. Both completed, and HTML plus all four generated assets matched across the two clean builds and the original Windows and Linux archives.

| Local Windows source tree | Executable SHA-256 | Derived normalized archive SHA-256 |
| --- | --- | --- |
| A | `99c2568a918879bc8cb3f36913b885d9b83ee36efddd35eee8e2624abe77dd50` | `1b502cfb96696a608c0d2baf0efcc7671e16fa295a000baeee117e63206c6de2` |
| B | `f65e62c2ba67ba628a8639cb582fee365fc7877be247f2c97d098116719aa06e` | `5f4713b9029b0c5dec980b7a2f8528bc4e13cc171550bb082d4328e0d80d5194` |

The executables were the same length and their .text, .data, .pdata and .reloc sections matched. The .rdata section differed, as did PE timestamps and CodeView identifiers. No build-directory marker was found in the captured CodeView entries. The two independently built binary digests propagated into distinct manifests and normalized archive digests. The normalization experiment held the other original package entries fixed. Separately, repacking each original archive’s identical compiled inputs and manifest produced the original ZIP and tar.gz SHA-256 on this host.

Identical inputs reproduced the archive encoding and built workstation assets. Bit-for-bit clean native rebuilds were not demonstrated. This review did not independently rebuild the Linux executable twice. A future effort can pin the native toolchain more fully and test deterministic linker and debug metadata, then repeat clean builds across controlled hosts. [Machine-readable comparison](reproducibility.json)
