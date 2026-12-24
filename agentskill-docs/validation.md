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
| Findings | Fail the command with exit status `1`. | Are advice, and the exit status stays `0`. |
| Use | Before a commit, and in CI. | On a schedule, or after larger changes. |

Warnings and notes do not fail `validate`, only errors do.

## What Validate Checks

- The document exists, and the reference that it links to does too.
- Each heading occurs once, and there is exactly one `## Free Region`.
- Local paths exist, and the file ends with a newline.
- `AGENTS.md` has at most 1,500 tokens. Above 1,000 there is a warning. Tokens
  are estimated from the number of words.
- The signature is present, or absent where it is turned off.
- Facts that a rule names exist in the evidence, and are not only inferred.
- `make`, `cargo`, and `agentskill` commands have support in the repository, such
  as a target in the `Makefile`.
- `AGENTS.reference.md` has a `## Provenance And Decisions` section with every
  field.
- Nested documents describe their scope, and do not repeat or contradict the
  rules that they inherit.

## What Drift Reports

`drift` collects the evidence again and compares. A document is `stale` when a
path is broken, when its reference comes from another version of Agentskill, or
when another check finds a problem. A new commit alone is only a note, since most
commits do not change guidance.

## Scopes And Signatures

Both commands check every managed scope. Limit them with `--scope`, as described
in [Scopes](./scopes.md):

```bash
agentskill validate <repo> --scope packages/api --signature auto
```

A project folder without guidance is only a note.

`--signature auto` follows `agentskill.toml`, which can turn the footer off with
`signature = false`. Use `on` or `off` to decide for one run without a change to
that file.

## Check In CI

This repository provides a GitHub Action for each command. Pin the Action to a
commit, and Agentskill to a release:

```yaml
- uses: actions/checkout@v7

- uses: airscripts/agentskill/agentskill-actions/validate@<commit-sha>
  with:
    version: 2.1.0

- uses: airscripts/agentskill/agentskill-actions/drift@<commit-sha>
  with:
    version: 2.1.0
```

`validate` fails the job when a document is invalid, and `drift` does not. Both
write a summary of the job and return the path of their JSON report as the output
`report-path`. `drift` also returns `stale`.

A Linux runner needs glibc 2.39 or newer for releases up to 2.1.0, such as
`ubuntu-24.04`, and glibc 2.28 or newer for later ones.

Set `source: "true"` to use a program that the job has built and put on the
`PATH` instead of a release. The workflow of this repository does that.
