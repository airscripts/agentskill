import type { Loader } from "astro/loaders";
import { defineCollection } from "astro:content";

import { docsSources, finishHtml, readDocsSource } from "@/lib/docs";

/** Reads the docs from the files of the repository, so that the site holds no copy of them. */
const repositoryDocs: Loader = {
  name: "repository-docs",

  async load({ generateDigest, renderMarkdown, store }) {
    store.clear();

    for (const source of docsSources) {
      const { page, markdown } = readDocsSource(source);
      const rendered = await renderMarkdown(markdown);

      store.set({
        id: page.slug,
        data: { ...page },
        body: markdown,
        digest: generateDigest(markdown),
        rendered: { ...rendered, html: finishHtml(rendered.html) },
      });
    }
  },
};

export const collections = { docs: defineCollection({ loader: repositoryDocs }) };
