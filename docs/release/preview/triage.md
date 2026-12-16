# Local preview defect triage

Use a selected redacted diagnostic to prepare an issue draft in a new local Markdown file. Keep the draft local until an owner-approved reporting route is recorded.

```text
python examples/preview.py triage --diagnostic <diagnostics.json> --output <new-issue.md>
python examples/preview.py triage --diagnostic <diagnostics.json> --output <new-issue.md> --category reliability --impact blocked-evaluation
```

The draft records the first observed failure or unfinished phase, candidate, platform, expected and actual behavior, reproduction steps and sanitized observations. For example, a workstation authentication deadline is recorded as an unknown cause at the authentication phase, with the default category `needs-investigation` and severity `unassessed`. A completed successful report with no failure is refused. Use reported symptoms as leads for investigation.

The approved category labels cover security, correctness, interoperability, packaging, installation, reliability, performance, documentation and usability. Set `needs-investigation` when the evidence is ambiguous. Suggested technical severity and observed evaluator impact are separate fields, each editable during local review. Exclude personal paths, raw logs and any private artifact location from the draft.

The 96-bit duplicate fingerprint derives from the platform, architecture, phase, sanitized error and classification. It deliberately groups similar symptoms across candidate versions. Different causes can have the same symptom, and truncated hashes can theoretically collide. Compare the evidence before combining issues. The command does not create GitHub issues, email reports or transmit feedback.
