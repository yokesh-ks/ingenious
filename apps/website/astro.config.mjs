// The public Ingenious website (PRD 2.0 §18, Epic #417). Static output, so
// any static host can serve it.
//
// SITE_URL and SITE_BASE say where it is served. The Pages workflow sets
// them from GitHub Pages (#601): a project site lives under the
// repository's name, such as https://yokesh-ks.github.io/ingenious/.
// Without them the site builds for the root of any host.
import { defineConfig } from "astro/config";

export default defineConfig({
  site: process.env.SITE_URL || undefined,
  base: process.env.SITE_BASE || "/",
  output: "static",
  trailingSlash: "ignore",
  build: { format: "directory" },
  markdown: {
    // Both themes are written into the page; site.css shows the one that
    // matches the reader's setting.
    shikiConfig: {
      themes: { light: "github-light", dark: "github-dark" },
      defaultColor: false,
    },
  },
});
