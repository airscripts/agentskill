import { describe, expect, it } from "vitest";

import { cite, describe as describeValue, examples, follow } from "@/lib/examples";

describe("examples", () => {
  it("show documents that the program accepts", () => {
    expect(examples.length).toBeGreaterThanOrEqual(2);

    for (const { slug, validation } of examples) {
      expect(validation, slug).toMatchObject({ valid: true, errors: [], warnings: [] });
    }
  });

  it("number the evidence in the order in which the document uses it", () => {
    for (const { document, evidence, slug } of examples) {
      const used = document.parts.flatMap((part) => part.evidence ?? []);

      expect(used.length, slug).toBeGreaterThan(0);
      expect(used, slug).toEqual([...used].sort((left, right) => left - right));
      expect(Math.max(...used), slug).toBeLessThanOrEqual(evidence.length);
    }
  });

  it("show no rule without a citation, and no citation without a source", () => {
    for (const { document, evidence, slug } of examples) {
      const marked = document.parts
        .map(({ evidence: number, text }) => (number ? `{${number}}` : text))
        .join("");

      const rules = marked
        .slice(0, marked.indexOf("## Free Region"))
        .split("\n")
        .filter((line) => line && !line.startsWith("#") && !line.startsWith("```"));

      expect(rules.length, slug).toBeGreaterThan(0);

      for (const rule of rules) {
        const numbers = [...rule.matchAll(/\{(\d+)\}/g)].map(([, number]) => Number(number));

        expect(numbers.length, `${slug}: ${rule}`).toBeGreaterThan(0);

        for (const number of numbers) {
          const { confidence, name, sources } = evidence[number - 1]!;

          expect(sources.length, `${slug}: ${name}`).toBeGreaterThan(0);
          expect(["", "strong", "verified"], `${slug}: ${name}`).toContain(confidence);
        }
      }
    }
  });

  it("name sources that the repository has", () => {
    for (const { evidence, files, slug } of examples) {
      const paths = files.map(({ path }) => path);

      for (const source of evidence.flatMap(({ sources }) => sources)) {
        const exists = paths.some((path) => path === source || path.startsWith(`${source}`));

        expect(exists, `${slug}: ${source}`).toBe(true);
      }
    }
  });
});

describe("cite", () => {
  it("splits a text at its citations", () => {
    expect(cite("a b c", [{ text: "b", evidence: 1 }])).toEqual([
      { text: "a " },
      { evidence: 1, text: "b" },
      { text: " c" },
    ]);
  });

  it("fails on a text that is missing or not unique", () => {
    expect(() => cite("a", [{ text: "b", evidence: 1 }])).toThrow();
    expect(() => cite("b b", [{ text: "b", evidence: 1 }])).toThrow();
  });
});

describe("evidence values", () => {
  it("follow a path and become short text", () => {
    const value = { list: [{ unit: "spaces", max_width: 100, none: null }] };

    expect(describeValue(follow(value, "list.0"))).toBe("unit: spaces, max width: 100");
    expect(() => follow(value, "list.1")).toThrow();
  });
});
