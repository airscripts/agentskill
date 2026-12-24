# Scopes

A scope is a folder with guidance of its own, such as one package of a monorepo.
An agent that works in it reads the `AGENTS.md` of that folder together with the
documents above it.

## Find Scopes

```bash
agentskill scopes <repo> --pretty
```

The command only reads. It lists the root, every folder with an `AGENTS.md` or
`AGENTS.reference.md`, and every folder with a project file such as
`Cargo.toml`, `package.json`, `pyproject.toml`, `go.mod`, `pom.xml`, or
`Makefile`.

| Status | Meaning |
| --- | --- |
| `managed` | The root document, or a nested document with a `## Scope` section. |
| `legacy` | A nested document without a `## Scope` section. It is only reported. |
| `candidate` | A project folder without guidance. Nothing is created for it by itself. |

## The Nearest Scope Wins

Guidance adds up from the root to the nearest scope. Where two rules disagree,
the nearest one wins. Each scope reports its `parent`, its `ancestors`, and its
`fallback`, which is the nearest managed scope above it.

Keep a shared rule in the highest scope it holds for, and do not repeat it below.
[`validate`](./validation.md) compares each document with the nearest managed one
above it. It reports a rule that is repeated word for word, and a rule that starts
with `never` where the other one starts with `always`.

## Scope Metadata

A nested document declares its place:

```markdown
## Scope

- Path: packages/api
- Parent: .
- Inheritance: additive; nearest scope wins.
```

It has a `## Free Region` of its own for your instructions.

`Path: .` in a nested document says that its folder is a repository of its own.
The whole folder is then left out of the list of scopes, and the checks skip it.

## Work On One Scope

`evidence`, `scopes`, `validate`, and `drift` accept `--scope` with a folder
relative to the root of the repository. Repeat it for more than one:

```bash
agentskill evidence <repo> --scope packages/api --pretty
agentskill validate <repo> --scope packages/api --scope packages/web
```

| Command | With `--scope` |
| --- | --- |
| `scopes` | Lists only the selected folders. |
| `evidence` | Limits `scopes` and `scope_evidence` to the selected folders. The facts and the output of the analyzers stay those of the whole repository. |
| `validate`, `drift` | Check the root as always, and of the nested documents only the selected ones. |

A folder that does not exist or lies outside the repository is an error. A
selected project folder without an `AGENTS.md` is only a note.

For each scope, `evidence` lists its own files, the files it inherits from, the
files connected by imports, and the sibling files that it leaves out, of which it
names at most 32.
