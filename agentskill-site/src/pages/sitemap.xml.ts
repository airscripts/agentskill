import type { APIRoute } from "astro";

import { paths } from "@/lib/pages";

export const GET: APIRoute = ({ site }) => {
  const urls = paths.map((path) => `  <url><loc>${new URL(path, site).href}</loc></url>`);

  const lines = [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">',
    ...urls,
    "</urlset>",
  ];

  return new Response(`${lines.join("\n")}\n`, { headers: { "Content-Type": "application/xml" } });
};
