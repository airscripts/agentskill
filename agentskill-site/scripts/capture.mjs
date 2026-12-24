// Runs the real program and keeps what it prints, so that the site shows nothing invented.
// `--check` writes nothing and fails when the kept output differs from the program's.
import { execFileSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const site = fileURLToPath(new URL("..", import.meta.url));
const repository = resolve(site, "..");
const captures = join(site, "src/data/captures");
const program = resolve(process.env.AGENTSKILL_BIN ?? join(repository, "target/debug/agentskill"));
const checkOnly = process.argv.includes("--check");

const BANNER = /[\u2550-\u256c\u2588]/;

if (!existsSync(program)) {
  console.error(`No program at ${program}. Run cargo build, or set AGENTSKILL_BIN.`);
  process.exit(2);
}

function run(args, cwd = repository) {
  return execFileSync(program, args, { cwd, encoding: "utf8" });
}

function help(args) {
  // The banner needs a font with box drawing characters, and says nothing.
  const lines = run([...args, "--help"])
    .split("\n")
    .filter((line) => !BANNER.test(line))
    .map((line) => line.trimEnd());

  return `${lines.join("\n").trim()}\n`;
}

function captureHelp() {
  const main = help([]);
  const list = main.slice(main.indexOf("Commands:"), main.indexOf("Options:"));
  const names = [...list.matchAll(/^ {2}([a-z]+) {2,}/gm)].map(([, name]) => name);
  const commands = names.filter((name) => name !== "help");

  return {
    version: run(["--version"]).trim(),
    main,
    commands: Object.fromEntries(commands.map((name) => [name, help([name])])),
  };
}

function captureExample(name) {
  const folder = join(site, "examples", name);
  const example = JSON.parse(readFileSync(join(folder, "example.json"), "utf8"));
  const workspace = realpathSync(mkdtempSync(join(tmpdir(), "agentskill-site-")));
  const target = join(workspace, name);
  const authored = join(folder, "document.md");

  try {
    // Outside this repository, so that its Git history does not appear in the evidence.
    cpSync(join(repository, example.fixture), target, { recursive: true });

    // Only where the program runs is replaced: a temporary path says nothing and always changes.
    const read = (args) =>
      JSON.parse(run(args, workspace), (_, value) =>
        typeof value === "string" ? value.replaceAll(target, `/${name}`) : value,
      );

    const evidence = read(["evidence", name]);

    if (existsSync(authored)) {
      cpSync(authored, join(target, example.document));
    }

    return { evidence, validation: read(["validate", name, "--signature", "auto"]) };
  } finally {
    rmSync(workspace, { recursive: true, force: true });
  }
}

const results = { help: captureHelp() };

for (const name of readdirSync(join(site, "examples")).sort()) {
  results[name] = captureExample(name);
}

const outdated = [];

for (const [name, value] of Object.entries(results)) {
  const file = join(captures, `${name}.json`);
  const content = `${JSON.stringify(value, null, 2)}\n`;
  const kept = existsSync(file) ? readFileSync(file, "utf8") : "";

  if (JSON.stringify(value) === (kept && JSON.stringify(JSON.parse(kept)))) {
    continue;
  }

  outdated.push(name);

  if (!checkOnly) {
    writeFileSync(file, content);
  }
}

if (checkOnly && outdated.length > 0) {
  console.error(
    `The program prints something else than the site shows: ${outdated.join(", ")}.\n` +
      "Run cargo build and pnpm capture, then commit src/data/captures.",
  );
  process.exit(1);
}

console.log(outdated.length > 0 ? `Updated: ${outdated.join(", ")}.` : "Everything is current.");
