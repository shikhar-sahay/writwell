# Synthetic preview diagnostics

Keep a failed synthetic run with `--keep`, or select the JSON report emitted by an earlier run. Run diagnosis locally from the verified M11 evaluation package or an earlier verified package that includes the preview diagnostics command.

```text
python examples/preview.py diagnose --run <retained-run> --output <new-directory>
python examples/preview.py diagnose --report <report.json> --previous-report <earlier-report.json> --output <new-directory>
```

Run mode verifies the synthetic workspace marker and acquires its runner lock. An active runner prevents checkpoint reads. A stopped runner can leave a committed checkpoint with its last active phase and a running outcome. Diagnosis reads that checkpoint without starting tools. A partial checkpoint write cannot substitute for the committed file. Use report mode for prerequisite failures that happened before a workspace was created, or when only an earlier export is available.

Without `--output`, the command prints sanitized JSON. With it, the command creates `diagnostics.json` and `diagnostics.md` in a new directory and prints the Markdown summary. Each file is bounded to 32 KiB. The bundle records package version and identity when established, platform, phase results, fixture counts, recovery, evidence, replay and verification summaries, with resource-limit observations. It reconstructs all fields using fixed labels, validated identity values and bounded observations. It excludes raw process output, authentication material, local paths, raw inputs, user-provided prose and signing fingerprints. Review files before sharing under an approved scope. There is no automatic upload.

Environment, installation, authentication, authorization, protocol, upstream, durability, evidence, replay, bounded verification and cleanup failures have separate categories. A generic timeout or I/O error keeps its observed phase and stays an unknown cause. The `--previous-report` comparison describes agreement between the two selected summaries. Matching observations cannot establish that the reports came from independent executions.

If a run was interrupted, inspect its phase and any durable uncertainty before considering a repro. Use offline `resume` only for retained evidence. Start a fresh synthetic fixture for a new execution test. A retained workspace may still contain private synthetic credentials, a database and evidence. Keep those files local and use guarded cleanup when finished. [Toolkit guide](toolkit.md) · [Local triage](triage.md)

## Optional M11 runtime observations

An authenticated owner can save the JSON from `writwell operator --config gateway.json status` and add `--runtime-status owner-status.json` to the existing synthetic `diagnose` command. Store this input locally with the other protected fixture artifacts. The diagnostic exporter includes only fixed categories, bounded counts, elapsed seconds and deployment mode. The raw owner status and full logs remain local. [Operational maintenance](../../specifications/operational-maintenance.md)
