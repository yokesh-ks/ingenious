// The Fumadocs source for /docs (ADR 0034), built from the content/docs
// collections that scripts/sync-docs.mjs generates from docs/*.md.
import { toFumadocsSource } from "@fumadocs/astro/source";
import { getCollection } from "astro:content";
import { loader } from "fumadocs-core/source";

export const source = loader(toFumadocsSource(await getCollection("docs"), await getCollection("meta")), {
  baseUrl: `${import.meta.env.BASE_URL.replace(/\/$/, "")}/docs`,
});
