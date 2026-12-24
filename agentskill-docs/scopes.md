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
[`validate`](./validation.md) reports repeated and conflicting rules.

## Scope Metadata

A nested document declares its place:

```markdown
## Scope

- Path: packages/api
- Parent: .
- Inheritance: additive; nearest scope wins.
```

It has a `## Free Region` of its own for your instructions.

## Work On One Scope

`evidence`, `scopes`, `validate`, and `drift` accept `--scope` with a folder
relative to the root of the repository. Repeat it for more than one:

```bash
agentskill evidence <repo> --scope packages/api --pretty
agentskill validate <repo> --scope packages/api --scope packages/web
```

A path that does not exist or leaves the repository is an error.

For each scope, `evidence` lists its own files, the files it inherits from, the
files connected by imports, and the sibling files that it leaves out.
