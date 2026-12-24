export const THEME_STORAGE_KEY = "agentskill-theme";

const THEMES = ["system", "light", "dark"] as const;

export type Theme = (typeof THEMES)[number];

export function readTheme(stored: string | null | undefined): Theme {
  return THEMES.find((theme) => theme === stored) ?? "system";
}

export function nextTheme(theme: Theme): Theme {
  return THEMES[(THEMES.indexOf(theme) + 1) % THEMES.length]!;
}

export function themeLabel(theme: Theme): string {
  return `Theme: ${theme[0]!.toUpperCase()}${theme.slice(1)}`;
}

/** Without the attribute, the page follows the system. */
export function applyTheme(root: HTMLElement, theme: Theme): void {
  if (theme === "system") {
    delete root.dataset.theme;
  } else {
    root.dataset.theme = theme;
  }
}
