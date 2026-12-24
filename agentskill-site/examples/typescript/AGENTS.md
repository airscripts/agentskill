# AGENTS.md

## Mission And Repository Map

A small TypeScript package around one user service.

- `src/index.ts`: the entry point, which exports `runApp`.
- `src/user.ts`: `UserService`, imported by the entry point and its test.

## Non-Negotiables

- Keep `strict` on in `tsconfig.json`. Types are checked by `tsc`.
- Change `UserService` and its test together.

## Quick Start

```bash
npm test
```

## Implementation

- Indent with 2 spaces and leave out semicolons.
- Name classes in PascalCase and functions in camelCase.

## Testing

- Write tests with Vitest, beside the source file, like `src/user.test.ts`.

## Free Region

Maintainers write their own instructions here.

---

> Generated and maintained by [Agentskill](https://github.com/airscripts/agentskill).
> Do not touch this file. It is automatically managed by Agentskill.
