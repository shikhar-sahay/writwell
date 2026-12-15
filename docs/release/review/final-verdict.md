# Release readiness scorecard

| Area | Status | Evidence or prerequisite |
| --- | --- | --- |
| Functional correctness | Pass with documented limitations | Original package smoke and hosted build jobs, single configured local gateway scope |
| Authorization integrity | Pass with documented limitations | Independent effect checks on supported bindings, exact policy and durable permit boundary |
| Approval integrity | Pass with documented limitations | Exact authenticated single-use review with revision-bound mutation |
| Durable recovery | Pass with documented limitations | Process termination and protected SQLite state, unknown outcomes without redispatch |
| Evidence verification | Pass with documented limitations | Separate trusted key and checkpoint, signed coverage through the checkpoint |
| Replay correctness | Pass with documented limitations | Seven recorded decisions, divergence at receipt 3, explicit insufficiency |
| Bounded verification | Pass with documented limitations | Reproduced depth-two trace and explicit limited results |
| Operator security | Pass with documented limitations | Authenticated local HTTP and trusted local host/browser |
| Interoperability | Pass with documented limitations | Pinned TS and Python versions, modern stdio tools surface |
| Performance evidence | Pass with documented limitations | Verified raw sample statistics for a small synthetic Windows workload |
| Dependency security | Pass with documented limitations | Current registry advisory snapshots cover reported advisories |
| Package integrity | Pass | Original wrapper, expected archive digest, native target, manifests and extracted acceptance |
| Build provenance | Not verified | Signed provenance unavailable under the observed private repository configuration |
| Installation usability | Pass with documented limitations | Fresh Windows installation independently exercised. Ubuntu 24.04 producing job performed extraction and acceptance |
| Documentation accuracy | Pass with documented limitations | Revised dispatch ordering, measurement definitions, installation and claims |
| Third-party redistribution | Conditional | Confirm corrected notice coverage and obtain owner/legal clearance for the actual distribution |
| Naming | Blocked | Historical exact spelling in India and similar active AI writing software require owner review |
| Project licensing | Blocked | Owner must approve project licensing and contributor rights |
| Publication authorization | Blocked | Owner approval pending |

**Technical readiness:** The corrected Windows and Linux checkpoint passed the private matrix and both artifacts verified. Use the exact verified final revision for any owner-approved preview. The review found no confirmed critical or high-severity runtime defect within the evaluated boundary. [Security review](security-review.md) · [Artifact assurance](artifact-assurance.md)

**Artifact distribution readiness:** Conditional. Retain verified corrected packages, choose the digest/provenance channel, clear actual third-party and toolchain obligations, and approve recipients. The original archives served as review evidence and retained the notice gap. [Redistribution](redistribution.md)

**Legal and licensing readiness:** Blocked pending ownership, license, dependency redistribution and trademark clearance decisions. [Licensing options](license-options.md) · [Naming review](naming-review.md)

**Public publication readiness:** Blocked pending all owner decisions, a supported reporting and maintenance policy, and explicit permission to publish the exact commit and artifacts. [Decision register](owner-decisions.md) · [Release checklist](release-checklist.md)
