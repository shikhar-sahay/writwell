# Artifact visibility on the public source repository

The owner made the source repository public. M11 and WW-UI-01 engineering archives and verification records remain historical identities. Distribution and external evaluation remain on [HOLD](authorization.md).

During WW-OWNER-01, unauthenticated requests returned HTTP 200 for the four M11 and WW-UI-01 artifact metadata records, and HTTP 401 for their archive download endpoints. All four records were unexpired when checked. A GitHub sign-in requirement is insufficient to establish restricted distribution for a public repository. GitHub documents that signed-in readers can download workflow artifacts. A separate non-owner account was outside this review. [GitHub workflow artifact access](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/download-workflow-artifacts)

Current CI builds, verifies, and tests engineering archives on ephemeral Windows and Ubuntu runners. It records verification metadata in job logs. It has no upload step for engineering archives or raw browser diagnostics. Existing hosted records were left intact. Owner copies and their digests remain the archival record.

### Owner decision on historical artifacts

Treat unexpired historical downloads and browser traces as potentially available to signed-in readers. If restricting access is required before scheduled expiration, the owner can authorize removal of the affected hosted artifacts after checking preserved local copies. Access and retention changes require a separate decision. Review any previously public workflow logs for sensitive reporting before considering additional containment. A package filename or an engineering-only registry status controls intended use and is separate from GitHub access.
