import captured from "@/data/captures/help.json";

/** What `agentskill --help` printed when `pnpm capture` ran last. */
export const help: { version: string; main: string; commands: Record<string, string> } = captured;
