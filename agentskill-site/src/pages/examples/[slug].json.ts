import type { APIRoute, GetStaticPaths } from "astro";

import { examples } from "@/lib/examples";

export const getStaticPaths = (() =>
  examples.map(({ capture, slug }) => ({
    params: { slug },
    props: { capture },
  }))) satisfies GetStaticPaths;

export const GET: APIRoute = ({ props }) =>
  new Response(`${JSON.stringify(props.capture, null, 2)}\n`, {
    headers: { "Content-Type": "application/json" },
  });
