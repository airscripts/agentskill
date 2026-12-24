// Runs before a deploy: refuses the placeholder address, and a build made with another address.
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

import { siteUrl } from "../site.config.mjs";

const RESERVED = /(^|\.)(invalid|example|test|localhost|example\.(com|net|org))$/;

function problem() {
  const { hostname, origin, protocol } = new URL(siteUrl);

  if (RESERVED.test(hostname)) {
    return `${siteUrl} is a placeholder. Choose the address in agentskill-site/site.config.mjs.`;
  }

  if (protocol !== "https:" || origin !== siteUrl) {
    return `${siteUrl} has to be an https address without a path or a slash at its end.`;
  }

  const [, , build] = process.argv;

  if (!build) {
    return null;
  }

  const sitemap = join(build, "sitemap.xml");

  if (!existsSync(sitemap) || !readFileSync(sitemap, "utf8").includes(`<loc>${siteUrl}/</loc>`)) {
    return `The build in ${build} was not made for ${siteUrl}.`;
  }

  return null;
}

const message = problem();

if (message) {
  console.error(message);
  process.exit(1);
}

console.log(`The address is ${siteUrl}.`);
