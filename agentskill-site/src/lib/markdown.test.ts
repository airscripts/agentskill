import { describe, expect, it } from "vitest";

import { readCodeBlocks, readList, readSection, splitTitle } from "@/lib/markdown";

const document = `# Title

Intro.

## First

Text.

\`\`\`bash
# A comment, not a heading.
run first
\`\`\`

### Detail

More.

## Second

- One
- Two
`;

describe("markdown", () => {
  it("reads a section to the next heading of its level, and raises the headings in it", () => {
    const section = readSection(document, "First");

    expect(section).toMatch(/^Text\./);
    expect(section).toContain("# A comment, not a heading.\nrun first");
    expect(section).toContain("\n## Detail\n");
    expect(section).not.toContain("Second");
  });

  it("fails on a section that is gone", () => {
    expect(() => readSection(document, "Third")).toThrow('There is no section "Third".');
  });

  it("splits the title off", () => {
    expect(splitTitle(document)).toMatchObject({ title: "Title" });
    expect(() => splitTitle("## No Title\n")).toThrow();
  });

  it("reads code blocks and lists", () => {
    expect(readCodeBlocks(document)).toEqual([
      { language: "bash", code: "# A comment, not a heading.\nrun first" },
    ]);

    expect(readList(document)).toEqual(["One", "Two"]);
  });
});
