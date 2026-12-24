import { THEME_STORAGE_KEY, applyTheme, nextTheme, readTheme, themeLabel } from "@/scripts/theme";

const COPIED_MS = 2000;

function setUpThemeButton(button: HTMLButtonElement): void {
  let theme = readTheme(document.documentElement.dataset.theme);

  button.textContent = themeLabel(theme);

  button.addEventListener("click", () => {
    theme = nextTheme(theme);
    applyTheme(document.documentElement, theme);
    button.textContent = themeLabel(theme);

    try {
      localStorage.setItem(THEME_STORAGE_KEY, theme);
    } catch {
      // Without storage the choice holds for this page only.
    }
  });
}

function setUpCopyButton(button: HTMLButtonElement, status: HTMLElement): void {
  const target = button.dataset.copy
    ? document.getElementById(button.dataset.copy)
    : button.previousElementSibling;

  const text = button.textContent;
  let timer = 0;

  function show(result: string): void {
    window.clearTimeout(timer);
    button.textContent = result;
    status.textContent = result;

    timer = window.setTimeout(() => {
      button.textContent = text;
      status.textContent = "";
    }, COPIED_MS);
  }

  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(target?.textContent?.trim() ?? "");
      show("Copied");
    } catch {
      // Selected text can still be copied by hand, but only where it is visible.
      if (target) {
        const closed = target.closest("details");

        if (closed) {
          closed.open = true;
        }

        window.getSelection()?.selectAllChildren(target);
      }

      show("Press Ctrl+C");
    }
  });
}

const themeButton = document.querySelector<HTMLButtonElement>("[data-theme-button]");
const status = document.querySelector<HTMLElement>("[data-status]");

if (themeButton) {
  setUpThemeButton(themeButton);
}

if (status) {
  for (const button of document.querySelectorAll<HTMLButtonElement>("button.copy")) {
    setUpCopyButton(button, status);
  }
}
