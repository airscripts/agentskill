# AGENTS.md

## Mission And Repository Map

A Rust library crate named `demo`.

- `src/lib.rs`: the public API, which declares the modules.
- `src/parser.rs`: the parser, used by `src/lib.rs`.

## Non-Negotiables

- Keep lines within 100 characters, the limit in `rustfmt.toml`.
- Give a function at most 8 arguments, the limit in `clippy.toml`.

## Quick Start

```bash
cargo fmt --check
cargo clippy
cargo test
```

## Implementation

- Name types in PascalCase, and functions and modules in snake_case.

## Testing

- Put integration tests in `tests/`, in a file named after the module, like
  `tests/parser_test.rs`.

## Free Region

Maintainers write their own instructions here.

---

> Generated and maintained by [Agentskill](https://github.com/airscripts/agentskill).
> Do not touch this file. It is automatically managed by Agentskill.
