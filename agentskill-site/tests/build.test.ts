import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { gzipSync } from "node:zlib";

import { describe, expect, it } from "vitest";

import { siteUrl } from "../site.config.mjs";
import { help, unreleased } from "@/lib/help";
import { paths } from "@/lib/pages";
import { contentSecurityPolicy } from "@/lib/site";

const files = (readdirSync("dist", { recursive: true }) as string[]).filter((path) =>
  statSync(join("dist", path)).isFile(),
);

const read = (path: string) => readFileSync(join("dist", path), "utf8");
const pages = files.filter((path) => path.endsWith(".html"));
const html = new Map(pages.map((path) => [path, read(path)]));

const pathOf = (file: string) => `/${file.replace(/index\.html$/, "")}`;
const fileOf = (path: string) => (path.endsWith("/") ? `${path}index.html` : path).slice(1);

describe("every page", () => {
  it.each(pages)("%s has its own title and description", (page) => {
    const content = html.get(page)!;
    const others = [...html].filter(([name]) => name !== page).map(([, other]) => other);
    const title = /<title>([^<]+)<\/title>/.exec(content)![1]!;
    const description = /<meta name="description" content="([^"]+)"/.exec(content)![1]!;

    expect(others.some((other) => other.includes(`<title>${title}</title>`))).toBe(false);
    expect(others.some((other) => other.includes(`content="${description}"`))).toBe(false);
    expect(description.length).toBeLessThan(170);
    expect(content.match(/<h1[ >]/g)).toHaveLength(1);
    expect(content).toContain('<html lang="en">');
    expect(content).toMatch(
      new RegExp(`property="og:image" content="${siteUrl}/_astro/agentskill\\.[^"]+\\.png"`),
    );
  });

  it.each(pages)("%s runs under the strict policy", (page) => {
    const content = html.get(page)!;

    expect(content.replaceAll("&#39;", "'")).toContain(`content="${contentSecurityPolicy}"`);
    expect(content).not.toMatch(/<style|<[^>]+ style="|<[^>]+ on[a-z]+="/);

    for (const [, attributes, code] of content.matchAll(/<script([^>]*)>([\s\S]*?)<\/script>/g)) {
      expect(attributes).toMatch(/src="\//);
      expect(code).toBe("");
    }

    for (const [, address] of content.matchAll(
      /<(?:link|script|img)[^>]+(?:href|src)="([^"]+)"/g,
    )) {
      expect(address!.startsWith("/") || address!.startsWith(siteUrl)).toBe(true);
    }
  });

  it.each(pages)("%s has only links that lead somewhere", (page) => {
    for (const [, address] of html.get(page)!.matchAll(/<a [^>]*href="([^"]+)"/g)) {
      if (address!.startsWith("https://")) {
        continue;
      }

      const [path, anchor] = address!.split("#");
      const target = path ? fileOf(path) : page;

      expect(files, address).toContain(target);

      if (anchor) {
        expect(html.get(target), address).toContain(` id="${anchor}"`);
      }
    }
  });
});

describe("the text", () => {
  const texts = files.filter((path) => /\.(html|txt|xml|json|js|css)$/.test(path));

  it.each(texts)("%s has no middle dots, long dashes, or emojis", (path) => {
    expect(read(path)).not.toMatch(/[\u00b7\u2013\u2014]|&(middot|[mn]dash);|(?![\d#*])\p{Emoji}/u);
  });
});

describe("the examples", () => {
  it.each(["index.html", "examples/index.html"])("%s says where they come from", (page) => {
    const text = html.get(page)!.replace(/\s+/g, " ").replaceAll("&#39;", "'");

    expect(text).toMatch(
      /written for this page from (it|the evidence shown), after the rules of the skill/,
    );
    expect(text).toMatch(/evidence (below )?is (the program's own output|what the program prints)/);
  });
});

describe("the command help", () => {
  it("says whose output it is, and what is not released yet", () => {
    const text = html
      .get("docs/help/index.html")!
      .replace(/<[^>]+>/g, "")
      .replace(/\s+/g, " ");

    expect(text).toContain(`${help.version}. The program you have installed`);
    expect(text.includes("which is newer than the release")).toBe(unreleased.length > 0);
    expect(text.match(/Not released yet\./g) ?? []).toHaveLength(unreleased.length);
  });
});

describe("the build", () => {
  it("lists every page in the sitemap, and not the error page", () => {
    const sitemap = read("sitemap.xml");
    const built = pages.map(pathOf).filter((path) => path !== "/404.html");

    expect([...paths].sort()).toEqual(built.sort());

    for (const path of paths) {
      expect(sitemap).toContain(`<loc>${siteUrl}${path}</loc>`);
    }

    expect(read("robots.txt")).toContain(`${siteUrl}/sitemap.xml`);
    expect(html.get("404.html")).toContain('<meta name="robots" content="noindex">');
  });

  it("describes itself in llms.txt with addresses that exist", () => {
    const addresses = [...read("llms.txt").matchAll(/\]\((https:[^)#]+)/g)].map(([, url]) => url!);
    const own = addresses.filter((address) => address.startsWith(siteUrl));

    expect(own.length).toBeGreaterThan(10);

    for (const address of own) {
      expect(files).toContain(fileOf(address.slice(siteUrl.length)));
    }
  });

  it("sends the policy of the pages as a header too", () => {
    const headers = read("_headers");

    expect(headers).toContain(
      `Content-Security-Policy: ${contentSecurityPolicy}; frame-ancestors 'none'`,
    );

    expect(headers).toMatch(
      /^\/_astro\/\*\n {2}Cache-Control: public, max-age=31536000, immutable$/m,
    );
  });

  it("stays small", () => {
    const zipped = (path: string) => gzipSync(readFileSync(join("dist", path))).length;
    const total = (pattern: RegExp) =>
      files.filter((path) => pattern.test(path)).reduce((sum, path) => sum + zipped(path), 0);

    expect(total(/\.js$/)).toBeLessThan(4_000);
    expect(total(/\.css$/)).toBeLessThan(10_000);
    expect(total(/\.woff2$/)).toBeLessThan(60_000);
    expect(zipped("index.html")).toBeLessThan(12_000);
  });
});
