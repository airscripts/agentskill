// @ts-check
import { fileURLToPath } from "node:url";

import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "astro/config";

import { siteUrl } from "./site.config.mjs";

export default defineConfig({
  site: siteUrl,
  output: "static",
  trailingSlash: "always",
  // The content security policy allows files of the site only, so nothing may be put in the page.
  build: { inlineStylesheets: "never" },
  markdown: {
    // Colored code would need inline styles.
    syntaxHighlight: false,
    // Keeps "--flag" and "..." as they are written.
    smartypants: false,
  },
  devToolbar: { enabled: false },
  vite: {
    plugins: [tailwindcss()],
    build: { assetsInlineLimit: 0 },
    resolve: {
      alias: {
        "@": fileURLToPath(new URL("./src", import.meta.url)),
      },
    },
  },
});
