# Artifact assurance

## Original release candidate

Fresh authenticated downloads came from the private [Quality gates run](https://github.com/shikhar-sahay/writwell/actions/runs/49503360016) on `54f1ddb86583d5ca7a1e4b8d4a0c6577369a0eb9`. Both wrapper digests matched the GitHub artifact API. Both inner archives matched the baseline expected SHA-256 and package manifest, with commit, version, target, file size, mode, hash and three source lockfile commitments checked. Independent PE and ELF header checks confirmed x86_64. Both archives identify `0.1.0-dev.0`. Manifest counts exclude the manifest itself. [Machine-readable artifact report](artifact-review.json)

| Original archive | Artifact | Bytes | SHA-256 | Files in manifest |
| --- | --- | ---: | --- | ---: |
| Windows x86_64 ZIP | [16862722328](https://github.com/shikhar-sahay/writwell/actions/runs/49503360016/artifacts/16862722328) | 5,903,988 | `f322b3a81afa77ba06460369196a41116d3eabcc249974551edb6a1dcb409c4e` | 226 |
| Linux x86_64 tar.gz | [16862455778](https://github.com/shikhar-sahay/writwell/actions/runs/49503360016/artifacts/16862455778) | 6,269,135 | `c956c69b80093aa686cdfb16c9a57b54028c3ddc0f611f1665d47dfdc0ebcb15` | 228 |

The file list reconciles to a single CLI, installation/build metadata, one HTML document, four workstation assets, synthetic examples and license material. The independently walked file set had no unexpected entries, test executable, database, replay capture, separate signing material, development cache or credentials. A limited content scan checked PEM private-key markers, database magic at file start and exact owner-path markers, with zero matches. The review did not claim an exhaustive secret scan of compiled machine code.

The candidate parser rejects non-regular entries, path components outside its portable policy, case-fold duplicates, file/parent collisions and invalid sizes or modes. It verifies bounded files before creating a fresh extraction directory. Observed valid extraction covered the original Windows package locally and the original Linux archive in its hosted producing job. Verify a digest obtained through the authenticated release channel before extracting. A matching independently supplied digest proves correspondence. Authenticity still depends on trusting the source of that digest and the identity of the build.

## Native installation prerequisites

Original Windows PE imports include VCRUNTIME140.dll and Universal CRT API sets. Original Linux ELF imports include the glibc loader, libc, libm and libgcc_s.so.1. Version-need records include GLIBC_2.39. The install guide now calls out these external prerequisites and distinguishes the Python example from the packaged application. The Windows test ran on a host with the runtime already available. Provisioning a bare Windows OS was outside the review. [Native import records](native-imports.json) · [Install guide](../install.md)

## Provenance

This is a private user-owned repository. GitHub documents Enterprise Cloud eligibility for private repository attestations. The authenticated read of the attestation endpoint for the original Windows subject returned HTTP 404. The accessible API exposed no enterprise entitlement or signed attestation to verify. Ordinary GitHub artifact digests and verified job history support integrity and association with the commit. Signed origin provenance remains unavailable in this review. Preserve the current commitments and select a trusted distribution or signed provenance model before distributing. [GitHub eligibility and verification](https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations)
