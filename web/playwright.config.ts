import { existsSync } from "node:fs";
import { defineConfig, devices } from "@playwright/test";

// Any browser of the Chromium family does, so nothing has to be downloaded for the tests.
const browsers = [
  process.env.BOATHOUSE_TEST_BROWSER,
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
  "/usr/bin/chromium-browser",
  "/opt/pw-browsers/chromium",
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/Applications/Chromium.app/Contents/MacOS/Chromium",
  "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
  "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
];
const executablePath = browsers.find((path) => path && existsSync(path));
if (!executablePath) {
  throw new Error(
    "The browser tests need Chrome, Chromium, Edge or Brave. " +
      "Install one, or set BOATHOUSE_TEST_BROWSER to the path of its program.",
  );
}

// Several worktrees may run their checks at once, so each run takes a port of its own. The workers read this file
// again and have to come to the same answer.
process.env.BOATHOUSE_TEST_PORT ??= String(20_000 + Math.floor(Math.random() * 20_000));
const port = process.env.BOATHOUSE_TEST_PORT;

const { defaultBrowserType: _phone, ...phone } = devices["iPhone 15"];

export default defineConfig({
  testDir: "tests/browser",
  outputDir: "node_modules/.cache/playwright",
  forbidOnly: !!process.env.CI,
  reporter: "line",
  use: {
    baseURL: `http://127.0.0.1:${port}`,
    launchOptions: { executablePath },
    trace: "off",
  },
  projects: [
    { name: "desktop", use: { viewport: { width: 1280, height: 800 } } },
    { name: "phone", use: phone },
  ],
  webServer: {
    command: `pnpm exec vite build --mode pieces && pnpm exec vite preview --outDir .test --host 127.0.0.1 --port ${port} --strictPort`,
    url: `http://127.0.0.1:${port}`,
  },
});
