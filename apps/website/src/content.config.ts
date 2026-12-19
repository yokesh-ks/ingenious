// The docs route (#600, ADR 0034), rendered by Fumadocs from the
// generated content/docs/*.mdx mirror (scripts/sync-docs.mjs).
import { metaLoader, pageLoader } from "@fumadocs/astro/loaders";
import { defineCollection } from "astro:content";

export const collections = {
  docs: defineCollection({ loader: pageLoader() }),
  meta: defineCollection({ loader: metaLoader() }),
};
