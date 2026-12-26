import { defineConfig } from "@playwright/test";
import { shared } from "../../../playwright.config";

/** The run that `killed.spec.ts` starts and kills. */
export default defineConfig({
  ...shared,
  testDir: ".",
  testMatch: "run.ts",
  outputDir: "../../../node_modules/.cache/playwright-killed",
  // One, where the shared ones would make a run in each.
  projects: [{ name: "killed" }],
  timeout: 60_000,
});
