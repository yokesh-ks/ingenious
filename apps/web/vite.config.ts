/// <reference types="vitest/config" />
import path from "node:path";
import { tanstackRouter } from "@tanstack/router-plugin/vite";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

const host = process.env.INGENIOUS_HOST ?? "http://127.0.0.1:3000";

export default defineConfig({
  plugins: [tanstackRouter({ target: "react", autoCodeSplitting: true }), react(), tailwindcss()],
  base: "/",
  resolve: {
    alias: {
      "@": path.resolve(import.meta.dirname, "./src"),
      // The interface text every surface shares (ADR 0026).
      "@locales": path.resolve(import.meta.dirname, "../../locales"),
      // The app's design tokens (docs/design/app).
      "@design": path.resolve(import.meta.dirname, "../../docs/design/app"),
    },
  },
  server: {
    port: 5173,
    fs: { allow: [".", "../../locales", "../../docs/design/app"] },
    // The Rust host owns the API and the event socket in development.
    proxy: {
      "/api": { target: host, ws: true },
      "/ws": { target: host.replace(/^http/, "ws"), ws: true },
      "/preview": { target: host, ws: true },
      // Artifact pages; a pattern, so client routes such as /artifacts stay here.
      "^/a/": { target: host },
    },
  },
  build: { outDir: "dist", sourcemap: true },
  test: {
    environment: "jsdom",
    setupFiles: ["./src/test/setup.ts"],
    include: ["src/**/*.test.{ts,tsx}", "scripts/**/*.test.{ts,mjs}"],
    css: false,
    globals: true,
  },
});
