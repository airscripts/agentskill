# Agentskill Documentation

This directory contains user-facing product and command documentation for the
Rust agentskill workspace. The website in
[`agentskill-site/`](../agentskill-site/) is built from these files.

- [`agents.md`](./agents.md) shows how a coding agent uses Agentskill.
- [`cli.md`](./cli.md) documents the executable command surface.
- [`generation.md`](./generation.md) explains the workflows, depth views, and
  budgets of the skill.
- [`scopes.md`](./scopes.md) explains guidance for parts of a repository.
- [`validation.md`](./validation.md) documents the document checks, locally and
  in CI.
- [`architecture.md`](./architecture.md) documents crate ownership, data flow,
  analyzer/evidence contracts, document validation, CI, releases, and extension
  paths.

The installed command's `--help` output remains the authoritative flag
reference.
