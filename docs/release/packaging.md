# Private candidate packaging

Build with the pinned Rust 1.100.1 toolchain, Node 22.17.0, pnpm 10.12.4 and Python 3.13.5 on the declared Windows or Ubuntu 24.04 x86_64 target. Run the frozen frontend install and build, then the locked optimized CLI build.

```sh
pnpm --dir frontend install --frozen-lockfile
pnpm --dir frontend build
cargo fetch --locked --target "$(rustc --print host-tuple)"
cargo build --locked --release -p writwell-cli
python scripts/candidate.py build --output target/candidate
python scripts/candidate.py verify <archive> --commit <expected-commit> --sha256 <trusted-sha256> --extract <fresh-parent>
```

For PowerShell run `cargo fetch --locked --target (rustc --print host-tuple)`. The archive embeds a build identity consisting of development version, Git commit and target. The manifest lists file modes, sizes and SHA-256 hashes, toolchains, lockfile commitments and the supported protocol. The detached digest verifies the archive against a separately trusted source. The builder allows an explicitly marked development-only package for a tracked dirty tree.

Archive entries use fixed ordering and normalized metadata. Compilers, native tools and runner environments can affect build bytes. Repackaging one compiled input set and independently rebuilding are different measurements. The workflow associates candidate artifacts with the exact private repository commit. GitHub artifact attestations for private repositories require eligible Enterprise Cloud access. The authenticated repository information did not expose an eligible plan, and no signed attestation has been issued. [GitHub attestation eligibility](https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations) · [Install guide](install.md)

Version `0.1.0-dev.0` plus commit and target identifies an internal candidate. Configuration, SQLite ownership and migration, evidence, replay, model and API formats carry their own versions. Use the documented migration and compatible inputs. Downgrade remains unsupported.

The producer includes upstream notices from the locked target graph. Four exact crate versions need the [pinned source notices](../../third-party/README.md) because their registry archives omit the parent license. A graph entry with no matching notice fails package assembly. [Release assurance](review/artifact-assurance.md)

## Preview engineering registry

Use the [candidate registry and verifier](preview/candidates.md) for exact no-extraction checks and bounded comparisons. A private platform job adds an engineering-only registry sidecar to the built archive after packaged tests. It keeps the file identity and workflow evidence outside the archive it describes. The installer labels adjacent checksums separately from independently expected digests. A clean package copies tracked script and documentation bytes from the identified commit to avoid checkout line-ending variation.

## Managed configuration acceptance

M8 private engineering candidates retain the existing archive format, platform prerequisites and historical candidate identities. Hosted acceptance invokes the installed CLI in disposable fixture roots and adds a three-process MCP scenario and a management workstation browser case. See [M8 acceptance and candidate records](../engineering/handoffs/WW-M8-01.md).

## M9 engineering candidates

Private M9 builds use separate candidate identifiers and preserve earlier
records. Artifact identity comprises its source commit, archive checksum,
manifest checksum and recorded workflow run. Owner distribution permission
continues through the [private preview authorization record](preview/authorization.md).
