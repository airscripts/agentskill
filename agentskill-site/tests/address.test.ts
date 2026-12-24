import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { afterEach, beforeEach, describe, expect, it } from "vitest";

let folder: string;

beforeEach(() => {
  folder = mkdtempSync(join(tmpdir(), "agentskill-address-"));
  mkdirSync(join(folder, "scripts"));
  mkdirSync(join(folder, "dist"));
  cpSync("scripts/check-address.mjs", join(folder, "scripts/check-address.mjs"));
});

afterEach(() => {
  rmSync(folder, { recursive: true, force: true });
});

function check(address: string, built = address) {
  writeFileSync(join(folder, "site.config.mjs"), `export const siteUrl = "${address}";\n`);
  writeFileSync(join(folder, "dist/sitemap.xml"), `<loc>${built}/</loc>`);

  return spawnSync(process.execPath, ["scripts/check-address.mjs", "dist"], {
    cwd: folder,
    encoding: "utf8",
  });
}

describe("the check before a deploy", () => {
  it.each(["https://agentskill.invalid", "https://example.com", "http://agentskill.dev"])(
    "refuses %s",
    (address) => {
      expect(check(address).status).toBe(1);
    },
  );

  it("refuses a build for another address", () => {
    const { status, stderr } = check("https://agentskill.dev", "https://agentskill.invalid");

    expect(status).toBe(1);
    expect(stderr).toContain("was not made for");
  });

  it("accepts an address with its build", () => {
    expect(check("https://agentskill.dev").status).toBe(0);
  });
});
