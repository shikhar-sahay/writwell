# WW-UI-01 workstation redesign

WW-UI-01 starts from `c8ab5f46f02fe1c2fff515832b34804e16e30bdd`. The frozen M11 archives remain separately preserved and identified in the [M11 registry](../../release/preview/ww-m11-01-verified.json). This exception to the feature freeze covers workstation presentation and testing. External evaluation and distribution remain on HOLD.

## Audit and implementation

The baseline Chromium fixture exposed disproportionate page headings, a uniform KPI-grid introduction, loosely grouped navigation and long sequences of similarly styled panels. Recent committed evidence sat below runtime detail. Approval controls could be far from the request context on initial layouts. The dark-only appearance offered no working light or system option.

| Route | Work area | Existing data and actions |
| --- | --- | --- |
| Pairing | Local access and one-use code | Auth probe, bootstrap, expiry and logout |
| Overview | Live status rail and committed activity | Runtime, receipts, snapshot and heartbeat updates |
| Live Sessions | Searchable index and durable session inspector | Session, receipt and request reads, confirmed termination |
| Authorization contexts | Scoped authority and administrative sections | Context, workflow, approval, principal and revocation operations |
| Workflow | Committed lifecycle with request history | Workflow status and confirmed lifecycle transitions |
| Approvals | Review inbox, request binding and decision inspector | Approval history and exact revision-bound decisions |
| Contracts | Compiled fields with YAML source, separate draft workspace | Active contract, validation and structural comparison |
| Management | Trusted registry, server and policy revisions, proposals | Existing revision-bound preview, activation and rollback |
| Evidence | Filtered ledger and chain inspector, structured receipt detail | Receipt queries, key/checkpoint/bundle export and offline verification |
| Replay Lab | Trace preparation and recorded versus recomputed results | Offline replay and decision report export |
| Verification | Scenario editor, result summary and modeled steps | Bounded jobs, stored results, counterexample import/export and reproduction |
| Settings | Appearance and workspace preferences above runtime diagnostics | Existing trust, diagnostics and analysis capability information |

The build uses the existing React and TypeScript stack and system fonts. The operator API client, authorization and evidence engines, runtime, databases, and transports remain at the frozen implementation. The command palette contains route navigation only and follows the same scope as the sidebar. [Design system](../../design/design-system.md) · [Operator guide](../../workstation.md)

## Verification

The baseline six Chromium scenarios passed on a real isolated gateway. The redesigned suite retains those assertions and adds a real gateway case for dark, light and system appearance, local persistence, shortcut navigation, focus restoration, compact layouts, sign-out and local-only asset requests. Windows and Ubuntu packaging jobs use the existing archive verifier and packaged browser harness under a distinct WW-UI-01 candidate name. See the live session for exact acceptance status.

The review compares rendered browser captures from the baseline and redesign. Supplemental local measurements use the same Chromium browser, a synthetic gateway and the production asset build. This review does not establish broad assistive technology or production performance coverage.
