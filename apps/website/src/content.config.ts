// The repository's docs, published on the website (#600). The list of
// files is in src/data/docs.mjs.
import { defineCollection } from "astro:content";
import { glob } from "astro/loaders";
import { publishedDocs } from "./data/docs.mjs";

const docs = defineCollection({
  loader: glob({
    base: "../../docs",
    pattern: publishedDocs.map((id) => `${id}.md`),
  }),
});

export const collections = { docs };
