# CLI Reference

Both `agentskill` and `agsk` expose the same read-only commands.
`agentskill version` prints the same output as `agentskill --version`. It is not
released yet: 2.1.0 has only the option.

The program never writes or updates `AGENTS.md`. That is the work of your agent,
as described in [Use From An Agent](./agents.md).

| Command | Result |
| --- | --- |
| `version` | The installed version. Not released yet. |
| `analyze` | The output of all seven analyzers. It accepts several repositories. |
| `evidence` | Normalized facts with their sources, for the agent. |
| `scopes` | The folders that have, or could have, guidance of their own. |
| `scan` | Folder tree, file inventory, languages, and a suggested read order. |
| `measure` | Indentation, line lengths, blank lines, and whitespace. |
| `config` | Formatters, linters, type checkers, and project files. |
| `git` | Commit subjects, prefixes, branches, and merges. |
| `graph` | Internal imports, cycles, and boundaries. |
| `symbols` | Names of functions, types, and constants, and their patterns. |
| `tests` | Test frameworks, test files, fixtures, and commands. |
| `validate` | Errors and warnings in the documents. |
| `drift` | What has become outdated in the documents. |

## Options

| Option | Commands | Purpose |
| --- | --- | --- |
| `--pretty` | All | Indents the JSON. |
| `--out <FILE>` | All but `version` | Writes the JSON to a file instead of stdout. |
| `--lang <LANG>` | `analyze`, `evidence`, `scan`, `measure`, `graph`, `symbols` | Limits the analysis to one language, such as `rust`. |
| `--scope <PATH>` | `evidence`, `scopes`, `validate`, `drift` | Selects a folder. It can be repeated. [Scopes](./scopes.md#work-on-one-scope) says what each command limits. |
| `--budget <BUDGET>` | `evidence` | `compact`, `standard`, or `deep`. |
| `--signature <SIGNATURE>` | `validate`, `drift` | `auto`, `on`, or `off`. |

The path for `--out` is relative and stays inside the current folder.

## Evidence Workflow

`evidence` is the main input for the skill:

```bash
agentskill evidence <repo> --pretty
agentskill evidence <repo> --scope packages/api --budget compact --pretty
```

It returns schema version 4 with the Agentskill version, repository revision
metadata, normalized facts, confidence, evidence paths, scope metadata, local
and inherited file sets, and analyzer output. Facts are compact on purpose. The
agent still has to read source files and to ask maintainers for their decisions.

[Generation Modes](./generation.md#budgets) lists what each budget allows, and
[Scopes](./scopes.md#work-on-one-scope) lists what `--scope` limits: the facts stay
those of the whole repository.

## Document Checks

```bash
agentskill validate <repo> --pretty
agentskill drift <repo> --pretty
```

`validate` finds errors, and `drift` finds what is no longer current. Both always
check the root. See
[Validation](./validation.md) for every check, the signature modes, and the
GitHub Actions.

## Exit Status And Output

Successful commands write JSON and exit `0`. Analyzer failures are represented
as JSON error payloads and exit `1`. Invalid paths and output failures are
reported on stderr and exit `1`. A wrong command line exits `2`. `validate` also
exits `1` when a document has an error. `--out` accepts a safe relative output
path; without it, JSON is written to stdout.

To install the program, see [Installation](../README.md#installation). Use
`agentskill --help` and `agentskill <command> --help` for the exact syntax.
