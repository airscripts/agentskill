# Agentskill Actions

This directory contains reusable GitHub Actions for Agentskill.

## Drift

Use [`drift/`](drift/) to run an advisory drift check. The action reports
findings without failing the workflow.

## Validate

Use [`validate/`](validate/) to run the strict document validation check. The
action fails when the repository documents are invalid.

Both actions require a checked-out repository. Release mode requires a pinned
Agentskill release tag; the repository's own workflow uses source mode to test
the checked-out CLI without depending on a published release.

The Actions of release 2.1.0 cannot install a release, and the fix is not released
yet. Until it is, pin a commit of `main` that has `install.sh` in its root folder.

A release is installed below `RUNNER_TEMP` by [`install.sh`](../install.sh) or
[`install.ps1`](../install.ps1), the installers that people use too. A Linux
runner needs glibc 2.39 or newer for releases up to 2.1.0, such as
`ubuntu-24.04`, and glibc 2.28 or newer for later ones.
