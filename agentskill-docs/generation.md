# Generation Modes

The skill writes documents. The program never does: it supplies the evidence and
checks the result. The complete contract is in
[`SYSTEM.md`](../agentskill-skill/SYSTEM.md).

## Workflows

Ask your agent for a workflow by its name. These are workflows of the skill, not
commands of the program.

| Workflow | What it does | Writes documents |
| --- | --- | --- |
| `init` | Creates the first documents from the evidence and a few questions. | Yes |
| `enrich` | Adds depth to documents that exist. | Yes |
| `scope` | Creates or adopts guidance for the part of a repository that you select. | Yes |
| `update` | Compares the documents with new evidence and changes the managed sections. | Yes |
| `audit` | Reports stale versions, unsupported rules, contradictions, and broken references. | No |
| `explain` | Shows the facts, files, and decisions behind one rule. | No |

## Depth Views

Both documents come from one understanding of the repository.

- **Operational:** `AGENTS.md` is what an agent reads before each task. It holds
  500 to 1,000 tokens as a rule, and 1,500 at most.
- **Reference:** `AGENTS.reference.md` is optional and has no such limit. It
  holds architecture, reasons, evidence, and decisions, and an agent loads only
  the part that it needs.

`AGENTS.md` stays useful when nobody reads the reference.

## Sections

`AGENTS.md` is organized by the decisions an agent has to take. A section
without useful evidence is left out.

1. Mission and repository map
2. Non-negotiables
3. Don'ts
4. Quick-start commands
5. Change routing
6. Architecture rules
7. Implementation conventions
8. Testing and validation
9. Common change playbooks
10. Free Region
11. Further context

## Budgets

A budget limits how much evidence goes to the model and how much comes back.
Select one with `--budget` on [`evidence`](./cli.md#evidence-workflow):

| Mode | Input context | Output | Follow-up rounds |
| --- | ---: | ---: | ---: |
| `compact` | 4,000 tokens | 512 tokens | 1 |
| `standard` | 8,000 tokens | 1,000 tokens | 2 |
| `deep` | 16,000 tokens | 2,000 tokens | 4 |

`standard` is the default, and `compact` suits local models. The program prints
the numbers of the mode as `budget`, but it does not count tokens: the agent
harness has to keep to them.

In the evidence itself, only `compact` makes a difference. It cuts every list in
the output of the analyzers to 32 entries, and the suggested read order to 16. It
keeps every fact, the inferred ones too. `standard` and `deep` give the same
evidence.

## Signature

A managed document ends with this footer:

```markdown
---

> Generated and maintained by [Agentskill](https://github.com/airscripts/agentskill).
> Do not touch this file. It is automatically managed by Agentskill.
```

To leave it out, put this in `agentskill.toml` at the root of the repository:

```toml
signature = false
```
