import { existsSync } from "node:fs";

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
export function findBrowser(): string {
  const found = browsers.find((path) => path && existsSync(path));
  if (found) return found;
  throw new Error(
    "The browser tests need Chrome, Chromium, Edge or Brave. " +
      "Install one, or set BOATHOUSE_TEST_BROWSER to the path of its program.",
  );
}
