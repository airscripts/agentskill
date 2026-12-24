import { describe, expect, it } from "vitest";

import { agentPrompt, languages, summary, unixCommand, windowsCommand } from "@/lib/readme";
import { readRepositoryFile } from "@/lib/repository";

describe("the start page", () => {
  it("installs with the scripts that this repository has", () => {
    const address =
      /^(?:curl -fsSL|irm) https:\/\/raw\.githubusercontent\.com\/airscripts\/agentskill\/main\/(\S+) \| (?:sh|iex)$/;

    expect(address.exec(unixCommand)?.[1]).toBe("install.sh");
    expect(address.exec(windowsCommand)?.[1]).toBe("install.ps1");
    expect(readRepositoryFile("install.sh")).toContain("Usage: install.sh");
    expect(readRepositoryFile("install.ps1")).toContain("Usage: install.ps1");
  });

  it("gives agents the same commands as people", () => {
    expect(agentPrompt).toContain(unixCommand);
    expect(agentPrompt).toContain(windowsCommand);
  });

  it("reads the summary and the languages", () => {
    expect(summary).toContain("`AGENTS.md`");
    expect(summary).toMatch(/^[A-Z].+\.$/);
    expect(languages).toContain("Rust");
    expect(new Set(languages).size).toBe(languages.length);
  });
});
