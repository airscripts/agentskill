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

`validate` checks everything. `drift` leaves out what only a change of the
document itself can make wrong, such as its headings, and compares the reference
with the program and the commit. Everything else is one check with the same result
in both, for the root and for nested documents:

| Check | `validate` | `drift` |
| --- | --- | --- |
| The root has an `AGENTS.md`. | Error | Stops |
| `agentskill.toml`, if there is one, can be read. | Error | Stops |
| Each heading occurs once, and `AGENTS.md` has one `## Free Region`. | Error | No |
| `AGENTS.md` has at most 1,500 tokens. | Error | No |
| `AGENTS.md` has at most 1,000 tokens. | Warning | No |
| The file ends with a newline. | Warning | No |
| `AGENTS.md` names the `AGENTS.reference.md` beside it. | Error | No |
| The `AGENTS.reference.md` that `AGENTS.md` names exists. | Error | Error |
| [Paths and links](#paths-and-links) lead to a file or folder. | Error | Error |
| [Facts](#facts) are in the evidence. | Error | Error |
| Those facts are not merely inferred or uncertain. | Warning | Warning |
| [`make` and `cargo` commands](#commands) have support. | Warning | Warning |
| Git can tell which files it ignores. | Note | Note |
| The signature is there, or absent where it is turned off. | Error | Error |
| The reference has `## Provenance And Decisions` with every field. | Error | Error |
| The reference comes from this version of Agentskill. | No | Warning |
| The reference comes from this commit. | No | Note |

Tokens are estimated from the number of words. A new commit alone is only a note,
since most commits do not change guidance.

Nested documents have checks of their own:

| Check | `validate` | `drift` |
| --- | --- | --- |
| The `## Scope` section names the right path, parent, and inheritance. | Error | Error |
| There is a `## Scope` section. | Warning | Warning |
| No rule contradicts an inherited one. | Warning | Warning |
| No rule repeats an inherited one. | Note | Note |
| A project folder has guidance. | Note | Note |

## Paths And Links

The target of a Markdown link or image is a path when it ends like a common kind of
file, or has a slash and starts in a folder that exists. It starts at the folder of
the document, or at the root of the repository after a leading `/`. `/docs/` without
an ending is no path, since it can be a page of a website.

Text between backticks is a path when it is one word, and one of these holds:

- It ends like a common kind of file, and starts with a folder that exists, or with
  `.github`, `app`, `crates`, `docs`, `examples`, `lib`, `packages`, `scripts`, `src`,
  `test`, or `tests`: `src/lib.rs`. A line number can follow, as in `src/lib.rs:12`.
- It starts with a folder that exists and ends with a slash: `src/parser/`.

Such a path is right when it exists from the folder of the document or from the
root, or when a file or folder somewhere in the repository ends with it. So
`src/lib.rs` can be the one of a package. `src/index.js` is also right when there is
an `index.ts`, `index.tsx`, or `index.jsx`, as in an import.

There is no finding for these, because they can be right:

- Files that Git ignores, and everything in folders that tools fill, such as
  `target`, `dist`, `vendor`, and `node_modules`. Where Git cannot tell which files it
  ignores, no missing path is reported, and one note, `unchecked_paths`, says why. That is
  so when Git is not installed or fails, and in a repository that keeps its Git data or
  its list of patterns [elsewhere](./architecture.md).
- Paths in a submodule, in another repository below this one, or in a linked folder.
- Paths that leave the repository, by `..` or through a link, or start with `/` or `~`
  between backticks.
- Patterns such as `src/**/*.js`, whether a file matches or not. A rule often names
  what must not be there.
- Examples: names with `foo`, `baz`, `qux`, or `example`, names that start with
  `bar`, `my`, `some`, or `your`, and placeholders such as `docs/YYYY-MM-DD.md` and
  `path/to/file.rs`.
- Words with `@`, `$`, `<`, or another sign that a path seldom has, such as
  `@scope/pkg`, and words of more than 500 characters.
- Paths in other folders that do not exist, such as `data/users.json`, `owner/name.js`,
  and `example.com/file.md`. A program can write the first one somewhere else.
- Names without a folder between backticks, such as `config.toml`, for the same
  reason.

Nothing outside the repository is looked at, so a report never tells whether something is
there. The work for all paths together is limited, and what is left after that has no
finding. Only a repository made to slow the program down comes that far.

Blocks of code are not read for paths, whether they are fenced or indented. As in
Markdown, a backtick that is never closed ends at the next one in its paragraph or
item, so a path after it can be missed.

A sentence is not understood: "Do not add `src/utils.rs`" is reported while there is
no such file. Write a pattern, such as `**/utils.rs`, for what must not be there.

## Commands

A command is checked between backticks in the text and in blocks marked `bash`,
`console`, `sh`, `shell`, `shell-session`, `shellsession`, `terminal`, or `zsh`, when it
consists of plain words only. One with a variable, a quote, a pipe, or `&&` is not
checked. A block is read until its first `cd` or `<<`. When lines in it start with
`$ `, only those are commands.

- `make` needs its targets, as rules, files, or phony targets, in the Makefile
  beside the document, at the root, or in another folder. There is no finding for a
  command with an option, where Makefiles are only in other folders, where the one
  beside the document or at the root includes others or takes targets from variables
  or patterns, or where a tool such as CMake makes it. A Makefile that leads out of the
  repository or has more than a megabyte is not judged, and neither is a target outside.
- `cargo` needs a `Cargo.toml` anywhere in the repository, except for commands such
  as `cargo install`.
- All other commands pass.

## Facts

Text between backticks is a fact when it is written like an identifier in the
evidence: `architecture.monorepo_boundaries`, `configuration.signature`,
`language.rust` with a supported language, `test.command.1`,
`test.representative.rust`, or `tool.rust.linter`. In a repository with a
`pyproject.toml`, `tool.<name>.<name>` is a fact only when it ends in `formatter`,
`linter`, or `type_checker`, because its tables look the same.

Other words after `architecture.`, `configuration.`, and `language.` pass, even when
there is no such fact: `language.nope` looks like `language.id`, which is code.

## What They Do Not Notice

- **Paths in commands and blocks:** `cat src/gone.rs` passes, and so does a missing
  file in a drawing of the folders. Many such words are results of a command or
  examples.
- **Paths without an ending:** `src/gone` passes, since it can be a branch or plain
  text.
- **Files that moved:** `src/lib.rs` passes while another package has one.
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
