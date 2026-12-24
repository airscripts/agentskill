import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

import { THEME_STORAGE_KEY, applyTheme, nextTheme, readTheme, themeLabel } from "@/scripts/theme";

describe("theme", () => {
  it("follows the system unless a known theme is stored", () => {
    expect(readTheme(null)).toBe("system");
    expect(readTheme("sepia")).toBe("system");
    expect(readTheme("dark")).toBe("dark");
  });

  it("goes through every theme and back", () => {
    expect(nextTheme("system")).toBe("light");
    expect(nextTheme("light")).toBe("dark");
    expect(nextTheme("dark")).toBe("system");
    expect(themeLabel("dark")).toBe("Theme: Dark");
  });

  it("marks the page only for a chosen theme", () => {
    const root = { dataset: {} } as HTMLElement;

    applyTheme(root, "dark");
    expect(root.dataset.theme).toBe("dark");

    applyTheme(root, "system");
    expect(root.dataset).not.toHaveProperty("theme");
  });

  it("is stored under the name that the script in the head reads", () => {
    expect(readFileSync("public/theme.js", "utf8")).toContain(`"${THEME_STORAGE_KEY}"`);
  });
});
