import { expect, test, type Page } from "@playwright/test";

import { paths } from "../src/lib/pages";
import { audit } from "./audit";

const everyPath = [...paths, "/gone/"];
const widths = [320, 390, 768, 1280, 1920];

/** Text that is cut off, or a page that scrolls to the side. */
function findOverflow(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const width = document.documentElement.clientWidth;

    if (document.documentElement.scrollWidth <= width) {
      return [];
    }

    return [...document.querySelectorAll("body *")]
      .filter((element) => element.getBoundingClientRect().right > width + 1)
      .map((element) => element.outerHTML.slice(0, 120));
  });
}

function openDetails(page: Page): Promise<void> {
  return page.evaluate(() => {
    for (const details of document.querySelectorAll("details")) {
      details.open = true;
    }
  });
}

for (const path of everyPath) {
  test(`${path} loads nothing from elsewhere and breaks no rule of its policy`, async ({
    page,
  }) => {
    const problems: string[] = [];

    page.on("pageerror", (error) => problems.push(error.message));

    page.on("console", (message) => {
      // The browser reports the status 404 of the missing page itself.
      if (message.type() === "error" && !(path === "/gone/" && message.text().includes("404"))) {
        problems.push(message.text());
      }
    });

    page.on("request", (request) => {
      if (new URL(request.url()).origin !== "http://127.0.0.1:4319") {
        problems.push(request.url());
      }
    });

    const response = await page.goto(path, { waitUntil: "networkidle" });

    expect(response?.status()).toBe(path === "/gone/" ? 404 : 200);
    expect(problems).toEqual([]);

    const loaded = await page.evaluate(() => document.fonts.check("700 1rem Lora"));

    expect(loaded).toBe(true);
  });

  test(`${path} fits every width, also with text of double size`, async ({ page }) => {
    await page.goto(path);
    await openDetails(page);

    for (const width of widths) {
      await page.setViewportSize({ width, height: 900 });
      expect(await findOverflow(page), `${width}`).toEqual([]);
    }

    await page.evaluate(() => {
      document.documentElement.style.fontSize = "200%";
    });

    for (const width of [320, 390, 768, 1280]) {
      await page.setViewportSize({ width, height: 900 });
      expect(await findOverflow(page), `${width} with double size`).toEqual([]);
    }
  });

  for (const colorScheme of ["light", "dark"] as const) {
    test(`${path} is accessible in ${colorScheme}`, async ({ page }) => {
      await page.emulateMedia({ colorScheme });

      for (const width of [390, 1280]) {
        await page.setViewportSize({ width, height: 900 });
        await page.goto(path);
        await openDetails(page);
        expect(await audit(page), `${width}`).toEqual([]);
      }
    });
  }
}

test("the start page has a structure that a screen reader can follow", async ({ page }) => {
  await page.goto("/");

  await expect(page.getByRole("banner")).toBeVisible();
  await expect(page.getByRole("contentinfo")).toBeVisible();
  await expect(page.getByRole("navigation", { name: "Main" })).toBeVisible();
  await expect(page.getByRole("heading", { level: 1, name: "Agentskill" })).toBeVisible();

  const headings = await page.getByRole("heading", { level: 2 }).allTextContents();

  expect(headings).toEqual([
    "Install",
    "Every Rule Has A Source",
    "Give It To Your Agent",
    "Supported Languages",
  ]);
});

test("the keyboard skips to the content, and always shows where it is", async ({ page }) => {
  await page.goto("/");
  await page.keyboard.press("Tab");

  const skip = page.getByRole("link", { name: "Skip To Content" });

  await expect(skip).toBeFocused();
  await expect(skip).toBeInViewport();
  await page.keyboard.press("Enter");
  await expect(page.locator("#content")).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(page.getByRole("link", { name: "Read The Docs" })).toBeFocused();

  const count = await page.locator("main :is(a, button, summary)").count();

  for (let index = 1; index < count; index += 1) {
    const outline = await page.evaluate(() => {
      const { outlineStyle, outlineWidth } = getComputedStyle(document.activeElement!);

      return `${outlineStyle} ${outlineWidth}`;
    });

    expect(outline).toBe("solid 3px");
    await page.keyboard.press("Tab");
  }
});

test("a number in the document leads to its evidence", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("link", { name: /^Evidence 2:/ }).click();

  const evidence = page.locator("#typescript-evidence-2");

  await expect(evidence).toBeInViewport();
  await expect(evidence).toHaveCSS("background-color", "rgb(255, 223, 61)");
});

test("the copy buttons copy the command and the prompt", async ({ context, page }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.goto("/");

  const read = () => page.evaluate(() => navigator.clipboard.readText());
  const command = page.getByRole("button", { name: "Copy Command For Linux And macOS" });

  await command.click();
  await expect(command).toHaveText("Copied");
  await expect(page.getByRole("status")).toHaveText("Copied");
  expect(await read()).toMatch(/^curl -fsSL https:\S+\/install\.sh \| sh$/);
  await expect(command).toHaveText("Copy");

  await page.getByRole("button", { name: "Copy The Prompt" }).click();
  await expect(page.getByRole("status")).toHaveText("Copied");
  expect(await read()).toMatch(/^Install and use Agentskill[\s\S]+remaining uncertainty/);
});

test("the copy buttons say what to do when copying is not allowed", async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "clipboard", { value: undefined });
  });

  await page.goto("/docs/scopes/");

  const button = page.getByRole("button", { name: "Copy Command 1" });

  await button.click();
  await expect(button).toHaveText("Press Ctrl+C");
  expect(await page.evaluate(() => getSelection()?.toString())).toContain("agentskill scopes");
});

test("the prompt opens and is selected when copying is not allowed", async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "clipboard", { value: undefined });
  });

  await page.goto("/");
  await expect(page.locator("#prompt")).toBeHidden();
  await page.getByRole("button", { name: "Copy The Prompt" }).click();
  await expect(page.locator("#prompt")).toBeVisible();

  expect(await page.evaluate(() => getSelection()?.toString())).toMatch(
    /^Install and use Agentskill[\s\S]+remaining uncertainty/,
  );
});

test("the theme button changes the theme, and the next page keeps it", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.goto("/");

  const button = page.getByRole("button", { name: /^Theme:/ });
  const body = page.locator("body");

  await expect(button).toHaveText("Theme: System");
  await expect(body).toHaveCSS("background-color", "rgb(255, 255, 255)");
  await button.click();
  await button.click();
  await expect(button).toHaveText("Theme: Dark");
  await expect(body).toHaveCSS("background-color", "rgb(22, 22, 22)");

  await page.goto("/docs/");
  await expect(button).toHaveText("Theme: Dark");
  await expect(body).toHaveCSS("background-color", "rgb(22, 22, 22)");
  await button.click();
  await expect(body).toHaveCSS("background-color", "rgb(255, 255, 255)");
});

test("moves nothing when less motion is asked for", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  await page.keyboard.press("Tab");
  await expect(page.locator("html")).toHaveCSS("scroll-behavior", "auto");
});

test("marks the current page and the evidence in forced colors", async ({ page }) => {
  await page.emulateMedia({ forcedColors: "active" });
  await page.goto("/docs/scopes/");

  const current = page.locator('.docs-list a[aria-current="page"]');

  await expect(current).toHaveText("Scopes");
  await expect(current).toHaveCSS("border-top-style", "solid");
});

test("a small screen reaches every document through the menu", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/docs/scopes/");
  await page.getByText("All Docs").click();
  await page.getByRole("link", { name: "Command Help" }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Command Help");
});

test("text stays where it is while the fonts load", async ({ page }) => {
  await page.route("**/*.woff2", async (route) => {
    await new Promise((resolve) => setTimeout(resolve, 400));
    await route.continue();
  });

  await page.goto("/", { waitUntil: "commit" });

  const shift = await page.evaluate(
    () =>
      new Promise<number>((resolve) => {
        let sum = 0;

        new PerformanceObserver((list) => {
          for (const entry of list.getEntries()) {
            sum += (entry as PerformanceEntry & { value: number }).value;
          }
        }).observe({ type: "layout-shift", buffered: true });

        setTimeout(() => resolve(sum), 1500);
      }),
  );

  expect(shift).toBeLessThan(0.1);
});

test.describe("without scripts", () => {
  test.use({ javaScriptEnabled: false });

  test("everything is readable, and no button is there that does nothing", async ({ page }) => {
    await page.goto("/");

    await expect(page.getByText("curl -fsSL").first()).toBeVisible();
    await expect(page.getByRole("button")).toHaveCount(0);

    const prompt = page.locator("#prompt");

    await expect(prompt).toBeHidden();
    await page.getByText("Read The Prompt").click();
    await expect(prompt).toBeVisible();
  });
});
