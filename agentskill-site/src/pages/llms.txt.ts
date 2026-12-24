import type { APIRoute } from "astro";

import { docsGroups, docsPath } from "@/lib/docs";
import { examples } from "@/lib/examples";
import { summary, unixCommand, windowsCommand } from "@/lib/readme";
import { links, siteName } from "@/lib/site";

export const GET: APIRoute = ({ site }) => {
  const address = (path: string) => new URL(path, site).href;

  const docs = docsGroups.flatMap(({ name, pages }) => [
    `## ${name}`,
    "",
    ...pages.map(
      ({ description, slug, title }) => `- [${title}](${address(docsPath(slug))}): ${description}`,
    ),
    "",
  ]);

  const lines = [
    `# ${siteName}`,
    "",
    `> ${summary}`,
    "",
    "Install on Linux and macOS:",
    "",
    `    ${unixCommand}`,
    "",
    "Install on Windows, in PowerShell:",
    "",
    `    ${windowsCommand}`,
    "",
    ...docs,
    "## Examples",
    "",
    ...examples.map(
      ({ slug, summary: text, title }) => `- [${title}](${address(`/examples/#${slug}`)}): ${text}`,
    ),
    "",
    "## Source",
    "",
    `- [Repository](${links.repository}): Code, issues, and releases.`,
  ];

  return new Response(`${lines.join("\n")}\n`);
};
