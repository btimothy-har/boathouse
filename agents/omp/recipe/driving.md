# Working the browser with omp

Load `help://eval/browser` before the first call.

- **Open** each flow's tab with `browser.open({ name: "f1", url: "about:blank", viewport: { width: 1280, height: 800 }, allowed_domains: ["localhost"], app: "chromium" })`. `app: "chromium"` is omp's own browser. The relay is the person's signed-in Chrome: never use it. Apply `emulate`, `route` and `loadState` for the start state, then `goto` the start URL.
- **Before each step** record `nextSeq` from `await tab.console()` and `await tab.errors()`, and `(await tab.requests()).length`. What the step caused comes after them.
- **Find** with `role/button[name="Save"]`, `label/Email`, `text/Clear all`, and `testid/…` last. Keys: `tab.press("Tab")` for the element in focus, `tab.press("Enter", { selector: "label/Email" })` for another one.
- **Wait** with `waitForText`, `waitForUrl` and `waitForSelector`. `isVisible` and `isEnabled` look once and return at once, so call them only after a wait. For something that disappears: `tab.run(async ({ page }) => page.waitForFunction(() => !document.body.innerText.includes("Loading"), { timeout: 5000 }))`.
- **Read** with `tab.text`, `tab.value`, `tab.url()`, `ariaSnapshot`, and `document.activeElement` through `tab.evaluate`. `tab.screenshot({ silent: true })` gives the path of a screenshot.
- **Error and slow states:** `tab.route("**/api/items", { status: 500, contentType: "text/plain", body: "boom" })` before you navigate, with `delay: 1500` to hold an answer. `tab.emulate` takes the browser offline or slows it down, and is a phone with `{ device }`. `tab.devices()` lists the names.
- **Paste:** `clipboardPaste` can insert nothing here. When the field stays empty, use `document.execCommand("insertText", false, text)` on it and record the step as `substituted`.
- **Performance:** `tab.vitals()`, after a fresh `goto`. Right after a `reload` it can return zeros. INP 0 means that it was not measured.
- **At the end** `unroute` what you answered for, and close every tab.

axe has to be in the same expression that runs it, since `page.evaluate` does not see what `addScriptTag` put on the page:

```js
const source = await (await fetch("https://cdn.jsdelivr.net/npm/axe-core@4.14.0/axe.min.js")).text();
const digest = new Bun.CryptoHasher("sha384").update(source).digest("base64");
if (digest !== "lFUXB8tI4BaTE1bqxH9eeAXON2NH1qsdAhs7S5L++nUNP5QOy+hwr0C3TYEJUEl0") throw new Error("another axe-core");
const result = await tab.run(async ({ page }, src) => page.evaluate(
	`(async () => { ${src}; const r = await axe.run({ runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] });
	return { violations: r.violations.map(v => ({ id: v.id, impact: v.impact, help: v.help, targets: v.nodes.map(n => n.target.join(" ")) })), incomplete: r.incomplete.map(v => v.id) }; })()`,
), { args: [source] });
```
