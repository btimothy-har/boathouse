import { defineConfig } from "@playwright/test";
import { shared } from "./playwright.config";

export default defineConfig(shared, {
  testDir: "tests/real",
  outputDir: "node_modules/.cache/playwright-real",
});
