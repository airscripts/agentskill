import { defineConfig, devices } from "@playwright/test";

const address = "http://127.0.0.1:4319";

export default defineConfig({
  testDir: "./e2e",
  fullyParallel: true,
  workers: 2,
  forbidOnly: Boolean(process.env.CI),
  retries: process.env.CI ? 2 : 0,
  reporter: process.env.CI ? [["github"], ["html", { open: "never" }]] : "list",
  use: {
    baseURL: address,
    trace: "on-first-retry",
    launchOptions: { executablePath: process.env.CHROME_PATH },
  },
  webServer: {
    // --ignore-lock keeps the server in the foreground, so that Playwright can stop it.
    command: "pnpm preview --host 127.0.0.1 --port 4319 --ignore-lock",
    url: address,
    reuseExistingServer: false,
  },
  projects: [{ name: "chromium", use: { ...devices["Desktop Chrome"] } }],
});
