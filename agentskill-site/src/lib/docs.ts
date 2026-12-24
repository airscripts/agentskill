import { posix } from "node:path";

import { readSection, splitTitle } from "@/lib/markdown";
import { existsInRepository, readRepositoryFile, sourceUrl } from "@/lib/repository";

export interface DocsSource {
  slug: string;
  group: string;
  description: string;
  file: string;
  /** Only this section of the file, which then also gives the page its title. */
  section?: string;
}

export interface DocsPage {
  slug: string;
  title: string;
  group: string;
  description: string;
  file: string;
}

/** The pages in reading order. Their text and their titles come from the files. */
export const docsSources: DocsSource[] = [
  {
    slug: "installation",
    group: "Start Here",
    description: "Install, update, or build Agentskill on Linux, macOS, and Windows.",
    file: "README.md",
    section: "Installation",
  },
  {
    slug: "agents",
    group: "Start Here",
    description: "How a coding agent collects the evidence, writes the document, and checks it.",
    file: "agentskill-docs/agents.md",
  },
  {
    slug: "generation",
    group: "Guidance",
    description: "Workflows, depth views, sections, and budgets of the skill.",
    file: "agentskill-docs/generation.md",
  },
  {
    slug: "scopes",
    group: "Guidance",
    description: "Guidance for one package, service, or folder of a repository.",
    file: "agentskill-docs/scopes.md",
  },
  {
    slug: "validation",
    group: "Guidance",
    description: "Check documents with validate and drift, on your machine and in CI.",
    file: "agentskill-docs/validation.md",
  },
  {
    slug: "cli",
    group: "Reference",
    description: "Commands, options, output, and exit status.",
    file: "agentskill-docs/cli.md",
  },
  {
    slug: "languages",
    group: "Reference",
    description: "The languages that the analyzers read, and the formats beside them.",
    file: "README.md",
    section: "Supported Languages",
  },
  {
    slug: "architecture",
    group: "Reference",
    description: "Crates, evidence contract, document contract, and releases.",
    file: "agentskill-docs/architecture.md",
  },
];

/** This page is made from the output of the program, not from a file. */
export const helpPage: DocsPage = {
  slug: "help",
  title: "Command Help",
  group: "Reference",
  description: "What the program itself prints for --help.",
  file: "agentskill/src/lib.rs",
};

export function docsPath(slug: string): string {
  return `/docs/${slug}/`;
}

function anchorOf(section: string): string {
  return section.toLowerCase().replaceAll(" ", "-");
}

function resolveLink(target: string, folder: string): string {
  const [path = "", anchor = ""] = target.split("#");
  const file = posix.normalize(posix.join(folder, path)).replace(/\/$/, "");

  if (!existsInRepository(file)) {
    throw new Error(`${target} in ${folder} leads to no file of the repository.`);
  }

  if (file === "README.md" && anchor === "for-agents") {
    return "/#agents";
  }

  const page = docsSources.find(
    (source) => source.file === file && (!source.section || anchorOf(source.section) === anchor),
  );

  if (page) {
    return `${docsPath(page.slug)}${anchor && !page.section ? `#${anchor}` : ""}`;
  }

  return `${sourceUrl(file)}${anchor ? `#${anchor}` : ""}`;
}

/** Points links between files to pages of the site, or to GitHub for files without a page. */
export function rewriteLinks(markdown: string, file: string): string {
  return markdown.replaceAll(/\]\((?![a-z]+:|#)([^)\s]+)\)/g, (_, target: string) => {
    return `](${resolveLink(target, posix.dirname(file))})`;
  });
}

export function readDocsSource(source: DocsSource): { page: DocsPage; markdown: string } {
  const content = readRepositoryFile(source.file);
  const { title, body } = source.section
    ? { title: source.section, body: readSection(content, source.section) }
    : splitTitle(content);

  const { slug, group, description, file } = source;

  return {
    page: { slug, title, group, description, file },
    markdown: rewriteLinks(body, file),
  };
}

const FOCUSABLE = 'role="region" tabindex="0"';

const CODE = /<pre>(<code(?: class="language-(\w+)")?>)([\s\S]*?)<\/pre>/g;

const LANGUAGE_NAMES: Record<string, string> = {
  bash: "Command",
  json: "JSON",
  markdown: "Markdown",
  powershell: "Command",
  toml: "TOML",
  yaml: "YAML",
};

function isCommand(language?: string): boolean {
  return language === "bash" || language === "powershell";
}

/** Makes wide tables and code scroll by keyboard, and gives commands a button to copy them. */
export function finishHtml(html: string): string {
  let tables = 0;
  let blocks = 0;

  return (
    html
      .trim()
      // The policy of the site allows no inline styles.
      .replaceAll(/ style="text-align: ([a-z]+)"/g, ' class="align-$1"')
      .replaceAll(/<table>[\s\S]*?<\/table>/g, (table) => {
        tables += 1;

        return `<div class="wide-table" ${FOCUSABLE} aria-label="Table ${tables}">${table}</div>`;
      })
      .replaceAll(CODE, (_, opening: string, language: string | undefined, rest: string) => {
        blocks += 1;

        const name = `${LANGUAGE_NAMES[language ?? ""] ?? "Text"} ${blocks}`;
        const pre = `<pre ${FOCUSABLE} aria-label="${name}">${opening}${rest}</pre>`;
        const copy = `<button class="copy" type="button" aria-label="Copy ${name}">Copy</button>`;

        return `<div class="code">${pre}${isCommand(language) ? copy : ""}</div>`;
      })
  );
}

export const docsPages: DocsPage[] = [
  ...docsSources.map((source) => readDocsSource(source).page),
  helpPage,
];

export const docsGroups = [...new Set(docsPages.map(({ group }) => group))].map((name) => ({
  name,
  pages: docsPages.filter(({ group }) => group === name),
}));
