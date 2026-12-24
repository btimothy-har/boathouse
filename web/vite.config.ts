import { defineConfig } from "vitest/config";

export default defineConfig({
  build: { emptyOutDir: true },
  server: {
    proxy: { "/api": "http://127.0.0.1:7430", "/sign-in": "http://127.0.0.1:7430" },
  },
  test: { include: ["tests/*.test.{ts,tsx}"] },
});
