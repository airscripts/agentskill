import { readCodeBlocks, readList, readSection } from "@/lib/markdown";
import { readRepositoryFile } from "@/lib/repository";

const readme = readRepositoryFile("README.md");

function required<Value>(value: Value | undefined, name: string): Value {
  if (value === undefined) {
    throw new Error(`README.md has no ${name}. The start page needs it.`);
  }

  return value;
}

/** The sentence below the title and the badges. */
function readSummary(): string {
  const paragraph = readme.split("\n\n").find((part) => /^[A-Z][^\n]*/.test(part));

  return required(paragraph, "summary").replaceAll("\n", " ").trim();
}

function readInstallCommand(language: string): string {
  const blocks = readCodeBlocks(readSection(readme, "Installation"));
  const block = blocks.find((candidate) => candidate.language === language);

  return required(block, `installation command for ${language}`).code;
}

function readPrompt(): string {
  const [block] = readCodeBlocks(readSection(readme, "For Agents"));

  return required(block, "prompt for agents").code;
}

export const summary = readSummary();
export const unixCommand = readInstallCommand("bash");
export const windowsCommand = readInstallCommand("powershell");
export const agentPrompt = readPrompt();
export const languages = readList(readSection(readme, "Supported Languages"));
