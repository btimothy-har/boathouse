import { defineConfig, devices, type PlaywrightTestConfig } from "@playwright/test";
import { findBrowser } from "./tests/find-browser";

const { defaultBrowserType: _phone, ...phone } = devices["iPhone 15"];

/** What both suites share: this one, and the one against the real binary. */
export const shared: PlaywrightTestConfig = {
  forbidOnly: !!process.env.CI,
  reporter: "line",
  use: {
    launchOptions: { executablePath: findBrowser() },
    trace: "off",
  },
  projects: [
    { name: "desktop", use: { viewport: { width: 1280, height: 800 } } },
    { name: "phone", use: phone },
  ],
};

export default defineConfig(shared, {
  testDir: "tests/browser",
  outputDir: "node_modules/.cache/playwright",
  globalSetup: "./tests/browser/build.ts",
});
