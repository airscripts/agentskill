import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

import { existsInRepository, readRepositoryFile } from "@/lib/repository";

type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
type JsonObject = { [key: string]: Json };

interface EvidenceSelector {
  /** The identifier of a normalized fact. */
  id?: string;
  /** A path in the rest of the evidence, such as `measure.rust.indentation`. */
  path?: string;
  /** The fields to show when a value has more than the example needs. */
  only?: string[];
  source?: string;
}

interface Definition {
  title: string;
  summary: string;
  fixture: string;
  document: string;
  evidence: EvidenceSelector[];
  citations: { text: string; evidence: number }[];
}

interface Fact {
  id: string;
  confidence: string;
  value: Json;
  evidence: { path: string }[];
}

interface Capture {
  evidence: { facts: Fact[]; analyzers: JsonObject; [key: string]: unknown };
  validation: { valid: boolean; errors: string[]; warnings: string[] };
}

export interface EvidenceItem {
  number: number;
  name: string;
  value: string;
  confidence: string;
  sources: string[];
}

export interface DocumentPart {
  text: string;
  /** The number of the evidence behind this part. */
  evidence?: number;
}

export interface Example {
  slug: string;
  title: string;
  summary: string;
  fixture: string;
  files: { path: string; content: string }[];
  evidence: EvidenceItem[];
  document: { path: string; parts: DocumentPart[] };
  validation: Capture["validation"];
  capture: Capture["evidence"];
}

const folder = join(process.cwd(), "examples");

function pick(value: Json, only?: string[]): Json {
  if (!only || typeof value !== "object" || value === null || Array.isArray(value)) {
    return value;
  }

  return Object.fromEntries(
    only.map((key) => {
      if (value[key] === undefined) {
        throw new Error(`The evidence has no field "${key}".`);
      }

      return [key, value[key]];
    }),
  );
}

/** Writes a JSON value as short text, without the marks of JSON. */
export function describe(value: Json): string {
  if (Array.isArray(value)) {
    return value.map(describe).join(", ");
  }

  if (typeof value === "object" && value !== null) {
    return Object.entries(value)
      .filter(([, field]) => field !== null)
      .map(([key, field]) => `${key.replaceAll("_", " ")}: ${describe(field)}`)
      .join(", ");
  }

  return String(value);
}

export function follow(value: unknown, path: string): Json {
  const found = path.split(".").reduce<unknown>((current, key) => {
    return typeof current === "object" && current !== null
      ? (current as Record<string, unknown>)[key]
      : undefined;
  }, value);

  if (found === undefined) {
    throw new Error(`The evidence has nothing at "${path}".`);
  }

  return found as Json;
}

function selectEvidence(selector: EvidenceSelector, capture: Capture, number: number) {
  const { id, only, path, source } = selector;

  if (id) {
    const fact = capture.evidence.facts.find((candidate) => candidate.id === id);

    if (!fact) {
      throw new Error(`The evidence has no fact "${id}".`);
    }

    return {
      number,
      name: id,
      value: describe(pick(fact.value, only)),
      confidence: fact.confidence,
      sources: fact.evidence.map((entry) => entry.path),
    };
  }

  if (!path) {
    throw new Error("Evidence needs an id or a path.");
  }

  const root = path.startsWith("scopes.") ? capture.evidence : capture.evidence.analyzers;

  return {
    number,
    name: path,
    value: describe(pick(follow(root, path), only)),
    confidence: "",
    sources: source ? [source] : [],
  };
}

/** Splits a document at the texts that have evidence. */
export function cite(content: string, citations: Definition["citations"]): DocumentPart[] {
  const positions = citations
    .map(({ evidence, text }) => {
      const start = content.indexOf(text);

      if (start < 0 || content.includes(text, start + 1)) {
        throw new Error(`The document has to contain "${text}" once.`);
      }

      return { end: start + text.length, evidence, start, text };
    })
    .sort((left, right) => left.start - right.start);

  const parts: DocumentPart[] = [];
  let position = 0;

  for (const { end, evidence, start, text } of positions) {
    parts.push({ text: content.slice(position, start) }, { evidence, text });
    position = end;
  }

  return [...parts, { text: content.slice(position) }];
}

function listFiles(directory: string, prefix = ""): string[] {
  return readdirSync(join(directory, prefix), { withFileTypes: true })
    .flatMap((entry) => {
      const path = `${prefix}${entry.name}`;

      return entry.isDirectory() ? listFiles(directory, `${path}/`) : [path];
    })
    .sort();
}

function readExample(slug: string): Example {
  const read = (path: string) => readFileSync(join(process.cwd(), path), "utf8");
  const definition = JSON.parse(read(`examples/${slug}/example.json`)) as Definition;
  const capture = JSON.parse(read(`src/data/captures/${slug}.json`)) as Capture;
  const inFixture = `${definition.fixture}/${definition.document}`;
  const content = existsInRepository(inFixture)
    ? readRepositoryFile(inFixture)
    : read(`examples/${slug}/document.md`);

  return {
    slug,
    title: definition.title,
    summary: definition.summary,
    fixture: definition.fixture,
    files: listFiles(join(process.cwd(), "..", definition.fixture)).map((path) => ({
      path,
      content: readRepositoryFile(`${definition.fixture}/${path}`),
    })),
    evidence: definition.evidence.map((selector, index) =>
      selectEvidence(selector, capture, index + 1),
    ),
    document: { path: definition.document, parts: cite(content.trim(), definition.citations) },
    validation: capture.validation,
    capture: capture.evidence,
  };
}

const order = ["typescript", "rust", "monorepo"];

export const examples = readdirSync(folder)
  .sort((left, right) => order.indexOf(left) - order.indexOf(right))
  .map(readExample);
