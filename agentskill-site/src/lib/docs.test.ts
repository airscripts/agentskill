import { readdirSync } from "node:fs";

import { describe, expect, it } from "vitest";

import { docsPages, docsSources, finishHtml, readDocsSource, rewriteLinks } from "@/lib/docs";
import { findUnreleased, help, unreleased } from "@/lib/help";
import { readRepositoryFile } from "@/lib/repository";

const cliDocs = readRepositoryFile("agentskill-docs/cli.md");
const helpTexts = [help.main, ...Object.values(help.commands)];

describe("docs pages", () => {
  it("cover every document in agentskill-docs", () => {
    const files = readdirSync("../agentskill-docs").filter((name) => name !== "README.md");
    const index = readRepositoryFile("agentskill-docs/README.md");
    const shown = docsSources.map(({ file }) => file);

    for (const name of files) {
      expect(shown).toContain(`agentskill-docs/${name}`);
      expect(index).toContain(`(./${name})`);
    }
  });

  it("have a title, a description, and text", () => {
    for (const source of docsSources) {
      const { page, markdown } = readDocsSource(source);

      expect(page.title).toMatch(/^[A-Z]/);
      expect(page.description.length).toBeLessThan(160);
      expect(markdown.length).toBeGreaterThan(200);
    }

    expect(new Set(docsPages.map(({ slug }) => slug)).size).toBe(docsPages.length);
  });
});

describe("the CLI reference", () => {
  it("documents every command of the program, and no other", () => {
    const table = cliDocs.slice(cliDocs.indexOf("| Command |"), cliDocs.indexOf("## Options"));
    const documented = [...table.matchAll(/^\| `([a-z]+)` \|/gm)].map(([, name]) => name);

    expect(documented).toEqual(Object.keys(help.commands));
  });

  it("documents every option of the program with the commands that accept it", () => {
    const table = cliDocs.slice(cliDocs.indexOf("| Option |"), cliDocs.indexOf("The path for"));
    const rows = [...table.matchAll(/^\| `(--[a-z]+)[^`]*` \| ([^|]+) \|/gm)];
    const documented = new Map(rows.map(([, option, commands]) => [option!, commands!]));

    const accepted = new Map<string, string[]>();

    for (const [name, text] of Object.entries(help.commands)) {
      for (const [, option] of text.matchAll(/^ .*(--[a-z]+)(?= |$)/gm)) {
        accepted.set(option!, [...(accepted.get(option!) ?? []), name]);
      }
    }

    accepted.delete("--help");
    expect([...documented.keys()].sort()).toEqual([...accepted.keys()].sort());

    for (const [option, commands] of documented) {
      if (!commands.startsWith("All")) {
        const names = [...commands.matchAll(/`([a-z]+)`/g)].map(([, name]) => name);

        expect(names.sort(), option).toEqual(accepted.get(option)!.sort());
      }
    }
  });
});

describe("what is not released yet", () => {
  it("is what the changelog announces", () => {
    const changelog = (heading: string) =>
      `# Changelog\n\n## [${heading}]\n\n- Added a \`version\` command.\n\n## [1.0.0]\n\n- A \`scan\` command.\n`;

    expect(findUnreleased(changelog("Unreleased"))).toEqual(["version"]);
    expect(findUnreleased(changelog("2.0.0"))).toEqual([]);
  });

  it("has a label in the CLI reference, and nothing else has one", () => {
    const labelled = [...cliDocs.matchAll(/^\| `([a-z]+)` \|.*Not released yet\. \|$/gm)];

    const hint =
      'agentskill-docs/cli.md has to say "not released yet" for exactly the commands under ' +
      "[Unreleased] in CHANGELOG.md. After a release, remove the notes that CONTRIBUTING.md names";

    expect(
      labelled.map(([, name]) => name),
      hint,
    ).toEqual(unreleased);
    expect(/It is not\s+released\s+yet/.test(cliDocs), hint).toBe(unreleased.length > 0);
  });

  it("includes the Actions that can install a release", () => {
    const [, next] = readRepositoryFile("CHANGELOG.md").split(/^## \[/m);
    const waiting = /^Unreleased\][\s\S]*Fixed the `drift` and `validate` Actions/.test(next!);

    for (const path of ["agentskill-docs/validation.md", "agentskill-actions/README.md"]) {
      const hint =
        `${path} has to say "the fix is not released yet" while [Unreleased] in CHANGELOG.md ` +
        "has the fix of the Actions. After a release, remove the notes that CONTRIBUTING.md names";

      expect(/the fix is not\s+released\s+yet/.test(readRepositoryFile(path)), hint).toBe(waiting);
    }
  });
});

describe("versions in the docs", () => {
  it("are the version of this repository", () => {
    const version = readRepositoryFile("VERSION").trim();
    const architecture = readRepositoryFile("agentskill-docs/architecture.md");
    const action = readRepositoryFile("agentskill-docs/validation.md");

    expect(architecture).toContain(`"agentskill_version": "${version}"`);
    expect(architecture).toContain(`and the workspace version are \`${version}\``);
    expect([...action.matchAll(/^ +version: (.+)$/gm)].map(([, used]) => used)).toEqual([
      version,
      version,
    ]);
  });
});

describe("commands in the docs", () => {
  it("exist, and use options that exist", () => {
    const pages = docsSources.map((source) => readDocsSource(source).markdown);
    const lines = pages.join("\n").matchAll(/^\s*agentskill ([a-z]+) (<repo>.*)$/gm);
    let count = 0;

    for (const [line, name, rest] of lines) {
      const text = help.commands[name!];

      expect(text, line).toBeDefined();
      count += 1;

      for (const [option] of rest!.matchAll(/--[a-z]+/g)) {
        expect(text, line).toContain(option);
      }
    }

    expect(count).toBeGreaterThan(10);
  });

  it("are captured from the version of this repository", () => {
    expect(help.version).toBe(`agentskill ${readRepositoryFile("VERSION").trim()}`);
    expect(helpTexts.every((text) => text.includes("Usage: agentskill"))).toBe(true);
  });
});

describe("rewriteLinks", () => {
  const rewrite = (target: string) => rewriteLinks(`[text](${target})`, "agentskill-docs/cli.md");

  it("points to pages of the site where there is one", () => {
    expect(rewrite("./scopes.md")).toBe("[text](/docs/scopes/)");
    expect(rewrite("./generation.md#budgets")).toBe("[text](/docs/generation/#budgets)");
    expect(rewrite("../README.md#installation")).toBe("[text](/docs/installation/)");
    expect(rewrite("../README.md#for-agents")).toBe("[text](/#agents)");
  });

  it("points to GitHub for other files and folders", () => {
    const repository = "https://github.com/airscripts/agentskill";

    expect(rewrite("../LICENSE")).toBe(`[text](${repository}/blob/main/LICENSE)`);
    expect(rewrite("../agentskill-skill/")).toBe(
      `[text](${repository}/tree/main/agentskill-skill)`,
    );
  });

  it("leaves addresses and anchors alone, and fails on files that are gone", () => {
    expect(rewrite("https://example.com")).toBe("[text](https://example.com)");
    expect(rewrite("#here")).toBe("[text](#here)");
    expect(() => rewrite("./gone.md")).toThrow("leads to no file");
  });
});

describe("finishHtml", () => {
  it("makes tables and code reachable by keyboard, and lets only commands be copied", () => {
    const html = finishHtml(
      '<table></table><pre><code class="language-bash">a</code></pre>' +
        '<pre><code class="language-json">b</code></pre>',
    );

    expect(html.match(/tabindex="0"/g)).toHaveLength(3);
    expect(html.match(/<button/g)).toHaveLength(1);
    expect(html).toContain('aria-label="Copy Command 1"');
  });
});
