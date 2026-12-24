import { repositoryUrl } from "@/lib/repository";

export const siteName = "Agentskill";

/** `public/_headers` sends the same policy, and a test compares the two. */
export const contentSecurityPolicy = [
  "default-src 'none'",
  "script-src 'self'",
  "style-src 'self'",
  "img-src 'self'",
  "font-src 'self'",
  "base-uri 'none'",
  "form-action 'none'",
].join("; ");

export const links = {
  repository: repositoryUrl,
  releases: `${repositoryUrl}/releases`,
  changelog: `${repositoryUrl}/blob/main/CHANGELOG.md`,
  license: `${repositoryUrl}/blob/main/LICENSE`,
  issues: `${repositoryUrl}/issues`,
};
