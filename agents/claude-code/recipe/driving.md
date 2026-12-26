# Working the browser with Claude Code

You have no browser tool here. Write a Playwright script for each flow, as an `.mjs` file with `import { chromium, devices } from "playwright"`, and run it with `node`.

- **Playwright:** use the repository's own when it has one, `playwright` or `@playwright/test`. Otherwise install it in the temporary folder that has the plan, never in the repository: `npm init -y && npm install playwright`. That downloads no browser.
- **Browser:** try `chromium.launch({ channel: "chrome" })` first. It starts the Chrome that is installed, headless and with an empty profile, so the person's own windows and sign-ins stay out of it. When there is none, use another Chromium that is on the machine: the one that the repository's Playwright downloaded, or by `chromium.launch({ executablePath })` one below `~/.cache/puppeteer`, or Edge or Brave. Say in the report which one you used. When there is none at all, ask before you download one with `npx playwright install chromium`.
- **Keep it to the app:** answer for everything else with `context.route((url) => url.hostname !== "localhost", (route) => route.abort())`.
- **A flow** gets its own `browser.newContext({ viewport: { width: 1280, height: 800 } })`, or `newContext(devices["Pixel 7"])` for a phone. `storageState` brings a sign-in along.
- **What a step caused:** listen from the start with `page.on("console")`, `page.on("pageerror")`, `page.on("requestfailed")` and `page.on("response")`, and empty the lists before each step.
- **Find** with `getByRole("button", { name: "Save" })`, `getByLabel`, `getByText`, and `getByTestId` last.
- **Wait and assert** with `locator.waitFor()` and `page.waitForURL()`, then read `innerText()`, `inputValue()` or `page.url()` and compare. With `@playwright/test`, `expect(locator).toHaveText(…)` does both.
- **Error and slow states:** `page.route("**/api/items", (route) => route.fulfill({ status: 500, body: "boom" }))` before you navigate, with a pause before `fulfill` to hold an answer. `context.setOffline(true)` goes offline.
- **Focus:** `page.keyboard.press("Tab")`, then `page.evaluate(() => document.activeElement?.outerHTML.slice(0, 200))`.
- **Screenshots:** `page.screenshot({ path })`. Look at one with Read.
- **axe:** `page.addScriptTag({ path })` with the checked file, then `page.evaluate(() => axe.run(document, { runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] }))`.

Print one line for each step with its verdict and what you saw, and go on after a failed step that nothing else depends on. Close the browser in a `finally`, or it outlives the script.
