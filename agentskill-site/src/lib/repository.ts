import { existsSync, readFileSync, statSync } from "node:fs";
import { join, resolve } from "node:path";

export const repositoryUrl = "https://github.com/airscripts/agentskill";

/** Astro and Vitest both run in `agentskill-site`. */
const root = resolve(process.cwd(), "..");

export function readRepositoryFile(path: string): string {
  return readFileSync(join(root, path), "utf8");
}

export function existsInRepository(path: string): boolean {
  return existsSync(join(root, path));
}

export function sourceUrl(path: string): string {
  const kind = statSync(join(root, path)).isDirectory() ? "tree" : "blob";

  return `${repositoryUrl}/${kind}/main/${path}`;
}
