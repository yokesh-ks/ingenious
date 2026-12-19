// The public Ingenious website (PRD 2.0 §18, Epic #417). Static output, so
// any static host can serve it.
//
// SITE_URL and SITE_BASE say where it is served. The Pages workflow sets
// them from GitHub Pages (#601): a project site lives under the
// repository's name, such as https://yokesh-ks.github.io/ingenious/.
// Without them the site builds for the root of any host.
import { defineConfig } from "astro/config";
import tailwindcss from "@tailwindcss/vite";
import fumadocs from "@fumadocs/astro";

export default defineConfig({
  site: process.env.SITE_URL || undefined,
  base: process.env.SITE_BASE || "/",
  output: "static",
  trailingSlash: "ignore",
  build: { format: "directory" },
  // Fumadocs (ADR 0034) renders only the /docs route; its Tailwind CSS
  // and React islands are loaded by src/layouts/DocsLayout.astro alone,
  // every other page stays the plain .astro, no-framework site of 0032.
  integrations: [fumadocs({ components: "./src/components/mdx.tsx" })],
  vite: {
    plugins: [tailwindcss()],
  },
  markdown: {
    // Both themes are written into the page; site.css shows the one that
    // matches the reader's setting.
    shikiConfig: {
      themes: { light: "github-light", dark: "github-dark" },
      defaultColor: false,
    },
  },
});
