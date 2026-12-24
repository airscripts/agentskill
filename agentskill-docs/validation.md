# Validation

After your agent has written `AGENTS.md`, two commands check it. Both only read,
and neither runs the commands that a document mentions.

```bash
agentskill validate <repo> --pretty
agentskill drift <repo> --pretty
```

| Topic | `validate` | `drift` |
| --- | --- | --- |
| Question | Is the document correct? | Is it still current? |
| Result | `valid`, which is false after an error. | `stale`, which is true after an error or a warning. |
| Exit status | `1` after an error. | `0`, whatever it finds. |
| Use | Before a commit, and in CI. | On a schedule, or after larger changes. |

`drift` has nothing to compare when the root has no `AGENTS.md`, or when
`agentskill.toml` cannot be read. It then prints an error and exits with `1`.

## What They Check

| Check | `validate` | `drift` |
| --- | --- | --- |
| The root has an `AGENTS.md`. | Error | Stops |
| `agentskill.toml`, if there is one, can be read. | Error | Stops |
| Each heading occurs once, and `AGENTS.md` has one `## Free Region`. | Error | No |
| `AGENTS.md` has at most 1,500 tokens. | Error | No |
| `AGENTS.md` has at most 1,000 tokens. | Warning | No |
| The file ends with a newline. | Warning | No |
| `AGENTS.md` names its `AGENTS.reference.md`, and the file exists. | Error | No |
| Paths in code exist. | Error | Error, in the root only |
| The signature is there, or absent where it is turned off. | Error | Error |
| Facts that the document names are in the evidence. | Error, only beside a reference | Error |
| Those facts are not merely inferred or uncertain. | Warning, only beside a reference | Warning |
| `make`, `cargo`, and `agentskill` commands have support. | Warning, in nested documents only beside a reference | Warning |
| The reference has `## Provenance And Decisions` with every field. | Error | Error, in the root only |
| The reference comes from this version of Agentskill. | No | Warning |
| The reference comes from this commit. | No | Note |

"Beside a reference" means that the same folder has an `AGENTS.reference.md`.
Tokens are estimated from the number of words. A new commit alone is only a note,
since most commits do not change guidance.

Nested documents have checks of their own:

| Check | `validate` | `drift` |
| --- | --- | --- |
| The `## Scope` section names the right path, parent, and inheritance. | Error | No |
| There is a `## Scope` section. | Warning | Warning |
| No rule contradicts an inherited one. | Warning | Warning |
| No rule repeats an inherited one. | Note | Note |
| A project folder has guidance. | Note | Note |

## What They Do Not Notice

- **Links:** paths are read only from code, so a Markdown link to a missing file
  passes. In code, every word with a `/` counts as a path, and every word that
  ends in `.rs`, `.toml`, `.yml`, `.yaml`, or `.md`. A pattern such as `src/*.rs`
  is therefore reported as missing. Addresses with `http://` or `https://` are no
  paths. A path starts at the folder of the document, in nested documents too.
- **Commands in code blocks:** a block that names its language, such as `bash`, is
  not searched for commands. Write a command as inline code to have it checked.
- **Other commands:** `npm`, `pytest`, and all others pass. `make` needs the target
  in the `Makefile`. `cargo`, `agentskill`, and `agsk` only need a `Cargo.toml` in
  the folder of the document.
- **Contradictions in other words:** two rules contradict each other only when one
  starts with `always`, `must`, or `do`, the other with `never`, `must not`, or
  `do not`, and the rest is the same.
- **Rules further up:** a nested document is compared only with the nearest managed
  document above it, not with those above that one.
- **Nested documents without `## Scope`:** nothing else in them is checked.

## Scopes And Signatures

Both commands check the root and every nested document. `--scope` limits the
nested ones, as described in [Scopes](./scopes.md#work-on-one-scope):

```bash
agentskill validate <repo> --scope packages/api --signature auto
```

`--signature auto` follows `agentskill.toml`, which can turn the footer off with
`signature = false`. Use `on` or `off` to decide for one run without a change to
that file.

## Check In CI

This repository provides a GitHub Action for each command. Pin the Action to a
commit, and Agentskill to a release.

The Actions of release 2.1.0 cannot install the program, and the fix is not
released yet. Until it is, pin a commit of `main` that has `install.sh` in its
root folder, not the commit of the tag `2.1.0`. The program itself can be 2.1.0:

```yaml
- uses: actions/checkout@v7

- uses: airscripts/agentskill/agentskill-actions/validate@<commit-sha>
  with:
    version: 2.1.0

- uses: airscripts/agentskill/agentskill-actions/drift@<commit-sha>
  with:
    version: 2.1.0
```

`validate` fails the job when a document is invalid. `drift` fails it only when the
command cannot run, such as without an `AGENTS.md`. Both write a summary of the job and return the path of their JSON report as the output
`report-path`. `drift` also returns `stale`.

A Linux runner needs glibc 2.39 or newer for releases up to 2.1.0, such as
`ubuntu-24.04`, and glibc 2.28 or newer for later ones.

Set `source: "true"` to use a program that the job has built and put on the
`PATH` instead of a release. The workflow of this repository does that.
