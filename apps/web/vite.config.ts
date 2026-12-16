/// <reference types="vitest/config" />
import path from "node:path";
import { storybookTest } from "@storybook/addon-vitest/vitest-plugin";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { playwright } from "@vitest/browser-playwright";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  base: "/",
  resolve: {
    alias: {
      "@": path.resolve(import.meta.dirname, "./src"),
      // The string catalogues every surface shares (ADR 0026).
      "@locales": path.resolve(import.meta.dirname, "../../locales"),
    },
  },
  server: {
    // Let the dev server read the shared catalogues at the repository root.
    fs: { allow: [".", "../../locales"] },
    // The Rust server owns the API and the session WebSocket in development.
    proxy: {
      // `ws` carries the project terminal's socket, which lives under /api.
      "/api": {
        target: "http://127.0.0.1:3000",
        ws: true,
      },
      "/ws": {
        target: "ws://127.0.0.1:3000",
        ws: true,
      },
      // The preview proxy, with its apps' WebSockets for hot reload.
      "/preview": {
        target: "http://127.0.0.1:3000",
        ws: true,
      },
    },
  },
  build: {
    outDir: "dist",
  },
  test: {
    projects: [
      {
        extends: true,
        test: {
          name: "unit",
          environment: "jsdom",
          setupFiles: ["./src/test/setup.ts"],
          restoreMocks: true,
        },
      },
      {
        extends: true,
        plugins: [
          // The plugin will run tests for the stories defined in your Storybook config
          // See options at: https://storybook.js.org/docs/next/writing-tests/integrations/vitest-addon#storybooktest
          storybookTest({
            configDir: path.join(import.meta.dirname, ".storybook"),
          }),
        ],
        test: {
          name: "storybook",
          browser: {
            enabled: true,
            headless: true,
            provider: playwright({}),
            instances: [
              {
                browser: "chromium",
              },
            ],
          },
        },
      },
    ],
  },
});
