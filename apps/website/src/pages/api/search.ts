// Static search index for /docs (ADR 0034), built at site-build time
// from the same Fumadocs source as the pages.
import type { APIRoute } from "astro";
import { createFromSource } from "fumadocs-core/search/server";
import { source } from "../../lib/source";

const server = createFromSource(source, {
  language: "english",
});

export const GET: APIRoute = () => server.staticGET();
