// The public Ingenious website (PRD 2.0 §18, Epic #417). Static output, so
// any static host can serve it.
import { defineConfig } from "astro/config";

export default defineConfig({
  output: "static",
  trailingSlash: "ignore",
  build: { format: "directory" },
});
