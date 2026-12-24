# Use From An Agent

Agentskill splits the work in two. The program reads the repository and reports
facts with their sources. Your coding agent reads those facts, looks at the code
itself, and writes `AGENTS.md`.

## Paste The Prompt

The shortest way is the prompt in [For Agents](../README.md#for-agents). It
installs Agentskill when it is missing, collects the evidence, has the agent
write the documents, and checks the result.

## Install The Skill

The folder [`agentskill-skill/`](../agentskill-skill/) is a complete skill. An
agent harness that supports skills can install that folder as it is:

| File | Purpose |
| --- | --- |
| [`SKILL.md`](../agentskill-skill/SKILL.md) | The workflow, step by step. |
| [`SYSTEM.md`](../agentskill-skill/SYSTEM.md) | The contract for the documents that the agent writes. |
| [`references/`](../agentskill-skill/references/) | Mistakes to avoid when evidence becomes rules. |

The skill calls the `agentskill` program, so [install it](../README.md#installation)
first.

## What The Agent Does

1. It lists the parts of the repository that have, or could have, guidance of
   their own.

   ```bash
   agentskill scopes <repo> --pretty
   ```

2. It collects the evidence.

   ```bash
   agentskill evidence <repo> --pretty
   ```

3. It reads entry points, tests, manifests, and CI files itself, and asks only
   what neither the evidence nor the code can answer.
4. It shows its plan and the changes, and then writes the documents.
5. It checks them.

   ```bash
   agentskill validate <repo> --signature auto
   agentskill drift <repo> --signature auto
   ```

## How To Read A Fact

Every fact has an identifier, a scope, and a confidence. Most name the files that
they come from:

```json
{
  "id": "tool.typescript.type_checker",
  "category": "tool",
  "scope": "language:typescript",
  "value": "tsc",
  "confidence": "verified",
  "evidence": [{"path": "tsconfig.json"}]
}
```

A `verified` or `strong` fact can become a rule. An `inferred` or `uncertain` one
needs a look at the code, or an answer from a maintainer, first.

The list `evidence` is empty when no file says so, as for a test command that is
only inferred, or for `configuration.signature` without an `agentskill.toml`.

## Keep Your Own Instructions

Write your own instructions under `## Free Region` in `AGENTS.md`. The skill
keeps that section word for word when it updates the document. Everything
outside it is managed and may change.
