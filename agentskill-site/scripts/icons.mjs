// Draws the icons from the first letter of the wordmark. Run it only when the wordmark changes.
import { readFileSync } from "node:fs";

import { chromium } from "@playwright/test";

const font = readFileSync(new URL("../src/assets/fonts/lora.woff2", import.meta.url), "base64");

const icons = [
  { file: "favicon.png", size: 64 },
  { file: "apple-touch-icon.png", size: 180 },
];

const browser = await chromium.launch({ executablePath: process.env.CHROME_PATH });

try {
  for (const { file, size } of icons) {
    const page = await browser.newPage({ viewport: { width: size, height: size } });

    await page.setContent(`
      <style>
        @font-face { font-family: Lora; font-weight: 400 700; src: url(data:font/woff2;base64,${font}); }
        body { display: grid; place-items: center; height: 100vh; margin: 0; background: #000; }
        p { margin: 0; color: #fff; font: 700 ${size * 0.86}px/1 Lora; }
      </style>
      <p>A</p>
    `);

    await page.evaluate(() => document.fonts.ready);
    await page.screenshot({ path: new URL(`../public/${file}`, import.meta.url).pathname });
    await page.close();
  }
} finally {
  await browser.close();
}
