# AGENTS.md

## Mission And Repository Map

A small Rust crate.

- `src/lib.rs`: the public API, which uses `src/parser.rs`.
- `src/parser.rs`: the parser, tested by `tests/parser_test.rs`.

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

- Indent with 4 spaces.

## Testing

- Put integration tests in `tests/`, named after the module.

## Free Region

Maintainers write their own instructions here.

---

> Generated and maintained by [Agentskill](https://github.com/airscripts/agentskill).
> Do not touch this file. It is automatically managed by Agentskill.
