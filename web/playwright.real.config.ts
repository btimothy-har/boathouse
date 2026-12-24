import { defineConfig } from "@playwright/test";
import { shared } from "./playwright.config";

export default defineConfig(shared, {
  testDir: "tests/real",
  outputDir: "node_modules/.cache/playwright-real",
  // The server is started up to six times in one test, and CI has two processors for everything.
  timeout: 60_000,
});
