import captured from "@/data/captures/help.json";
import { readRepositoryFile } from "@/lib/repository";

/** What `agentskill --help` printed when `pnpm capture` ran last. */
export const help: { version: string; main: string; commands: Record<string, string> } = captured;

/** The commands that the changelog announces for the next release. */
export function findUnreleased(changelog: string): string[] {
  const [, next = ""] = changelog.split(/^## \[/m);

  return next.startsWith("Unreleased]")
    ? [...next.matchAll(/`([a-z]+)`\s+command\b/g)].map(([, name]) => name!)
    : [];
}

export const unreleased = findUnreleased(readRepositoryFile("CHANGELOG.md")).filter(
  (name) => name in help.commands,
);
