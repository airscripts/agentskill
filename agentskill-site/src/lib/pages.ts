import { docsPages, docsPath } from "@/lib/docs";

/** Every page that search engines should know. A test compares it with the build. */
export const paths = ["/", "/examples/", "/docs/", ...docsPages.map(({ slug }) => docsPath(slug))];
