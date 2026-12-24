import { resolve } from "node:path";
import { defineConfig } from "vitest/config";

// `--mode pieces` builds the page that the browser tests use to try single components.
export default defineConfig(({ mode }) => ({
  build:
    mode === "pieces"
      ? {
          outDir: ".test",
          emptyOutDir: true,
          rolldownOptions: {
            input: [resolve("index.html"), resolve("tests/browser/pieces.html")],
          },
        }
      : { outDir: "dist", emptyOutDir: true },
  server: {
    proxy: { "/api": "http://127.0.0.1:7430", "/sign-in": "http://127.0.0.1:7430" },
  },
  test: { include: ["tests/*.test.{ts,tsx}"] },
}));
