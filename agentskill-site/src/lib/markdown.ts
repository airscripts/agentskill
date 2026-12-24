export interface CodeBlock {
  language: string;
  code: string;
}

interface Heading {
  index: number;
  level: number;
  text: string;
}

const FENCE = /^\s*(`{3,}|~{3,})/;

/** Finds headings, but not the `#` comments in code blocks. */
function findHeadings(lines: string[]): Heading[] {
  const headings: Heading[] = [];
  let fence = "";

  lines.forEach((line, index) => {
    const marker = FENCE.exec(line)?.[1] ?? "";

    if (fence) {
      fence = marker.startsWith(fence) ? "" : fence;
      return;
    }

    if (marker) {
      fence = marker;
      return;
    }

    const heading = /^(#{1,6}) (.+)$/.exec(line);

    if (heading) {
      headings.push({ index, level: heading[1]!.length, text: heading[2]!.trim() });
    }
  });

  return headings;
}

/** Returns what is below a heading, with the headings in it raised to the level of that heading. */
export function readSection(markdown: string, title: string): string {
  const lines = markdown.split("\n");
  const headings = findHeadings(lines);
  const start = headings.find(({ text }) => text === title);

  if (!start) {
    throw new Error(`There is no section "${title}".`);
  }

  const end = headings.find(({ index, level }) => index > start.index && level <= start.level);
  const last = end?.index ?? lines.length;

  for (const { index, level, text } of headings) {
    if (index > start.index && index < last) {
      lines[index] = `${"#".repeat(level - 1)} ${text}`;
    }
  }

  return lines
    .slice(start.index + 1, last)
    .join("\n")
    .trim();
}

/** Splits a document into its title and the rest. */
export function splitTitle(markdown: string): { title: string; body: string } {
  const lines = markdown.split("\n");
  const [first] = findHeadings(lines);

  if (first?.level !== 1) {
    throw new Error("The document does not start with a title.");
  }

  return {
    title: first.text,
    body: lines
      .slice(first.index + 1)
      .join("\n")
      .trim(),
  };
}

export function readCodeBlocks(markdown: string): CodeBlock[] {
  const blocks = markdown.matchAll(/^```(\w*)\n([\s\S]*?)\n```$/gm);

  return [...blocks].map(([, language, code]) => ({ language: language!, code: code! }));
}

export function readList(markdown: string): string[] {
  return [...markdown.matchAll(/^- (.+)$/gm)].map(([, item]) => item!);
}
