// Takes the pictures of the mock and counts its pickers. Starts `pnpm prototype` on a port of its own and stops it.
import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { chromium } from "@playwright/test";
import { createServer } from "vite";

const [out, only] = process.argv.slice(2);
if (!out) throw new Error("Say which folder the pictures go to");
mkdirSync(out, { recursive: true });
const port = Number(process.env.PORT ?? 5191);
const loader = await createServer({
  appType: "custom",
  configFile: false,
  logLevel: "error",
  server: { middlewareMode: true, hmr: false, ws: false, watch: null },
});
const { findBrowser } = await loader.ssrLoadModule("/tests/find-browser.ts");
await loader.close();

const prototype = spawn(process.execPath, ["tests/prototype/serve.mjs"], {
  env: { ...process.env, PORT: `${port}` },
  stdio: ["ignore", "pipe", "inherit"],
});
await new Promise((ready, failed) => {
  prototype.stdout.on("data", (text) => `${text}`.includes(`${port}`) && ready());
  prototype.on("exit", () => failed(new Error("The prototype did not start")));
});
process.on("exit", () => prototype.kill());
const browser = await chromium.launch({ executablePath: findBrowser() });
const SIZES = { desktop: { width: 1280, height: 800 }, phone: { width: 393, height: 852 } };
const wants = (part) => !only || only === part;
const pickers = (page, inside) => page.locator(`${inside} select:visible`).count();
const settle = (page) => page.waitForTimeout(350);

async function open(size, look = {}) {
  const context = await browser.newContext({
    viewport: SIZES[size],
    hasTouch: size === "phone",
    isMobile: size === "phone",
    deviceScaleFactor: size === "phone" ? 2 : 1,
  });
  await context.addInitScript((values) => {
    for (const [name, value] of Object.entries(values)) localStorage.setItem(name, value);
  }, look);
  context.setDefaultTimeout(5000);
  const page = await context.newPage();
  page.on("pageerror", (error) => console.log(`page error: ${error.message}`));
  return page;
}

/** The whole of what scrolls, in one picture. */
async function whole(page, file, size) {
  const height = await page.evaluate(() => {
    const body = document.querySelector(".mock .page-body");
    return Math.ceil(innerHeight - body.clientHeight + body.scrollHeight);
  });
  await page.setViewportSize({ ...SIZES[size], height });
  await settle(page);
  await page.screenshot({ path: `${out}/${file}.png` });
  await page.setViewportSize(SIZES[size]);
}

if (wants("settings")) {
  const states = [
    ["Nothing set", "nothing-set"],
    ["One engine", "one-engine"],
    ["Two engines", "two-engines"],
    ["High set apart", "high-set-apart"],
    ["A worksite differs", "worksite-differs"],
  ];
  for (const size of Object.keys(SIZES)) {
    const page = await open(size);
    await page.goto(`http://127.0.0.1:${port}/#/settings`);
    const counts = [];
    for (const [name, file] of states) {
      await page.getByRole("button", { name, exact: true }).click();
      await settle(page);
      const mine = await pickers(page, ".settings");
      await whole(page, `settings-${file}-${size}`, size);
      const dialog = async (how) => {
        await page.getByRole("button", { name: "Change Field notes" }).click();
        await settle(page);
        const folded = await pickers(page, ".dialog");
        const all = await page.locator(".dialog select").count();
        const { height } = await page.locator(".dialog").boundingBox();
        console.log(
          `  ${size} ${name}, ${how} dialog: ${folded} pickers, ${all} unfolded, ${height}px`,
        );
        if (file === "worksite-differs") {
          await page.screenshot({ path: `${out}/settings-worksite-dialog-${how}-${size}.png` });
        }
        await page.getByRole("button", { name: "Cancel" }).click();
      };
      await dialog("new");
      const toggle = page.getByRole("button", { name: /^Show (today's|the new) page$/ });
      await toggle.click();
      await settle(page);
      const today = await pickers(page, ".settings");
      if (file === "two-engines") await whole(page, `settings-today-${size}`, size);
      await dialog("today");
      await toggle.click();
      counts.push(`${size} ${name}: ${mine} pickers, today ${today}`);
    }
    console.log(counts.join("\n"));
    await page.context().close();
  }
}

if (wants("look")) {
  const looks = {
    today: { "hopper:text": "Small", "hopper:room": "Tight" },
    default: {},
    "text-smallest": { "hopper:text": "Small" },
    "text-largest": { "hopper:text": "Larger" },
    "spacing-smallest": { "hopper:room": "Tight" },
    "spacing-largest": { "hopper:room": "Roomy" },
  };
  const views = {
    channel: "#/channels/1",
    board: "#/board",
    ticket: "#/tickets/2?worksite=%2Fwork%2Ftea-shop",
  };
  // The first visit reads what is new, so that all pictures after it show the same.
  const visit = await open("desktop");
  await visit.goto(`http://127.0.0.1:${port}/#/channels/1`);
  await visit.waitForTimeout(1500);
  await visit.context().close();
  for (const size of Object.keys(SIZES)) {
    for (const [look, values] of Object.entries(looks)) {
      const page = await open(size, values);
      for (const [view, hash] of Object.entries(views)) {
        await page.goto(`http://127.0.0.1:${port}/${hash}`);
        await settle(page);
        await page.screenshot({ path: `${out}/look-${view}-${look}-${size}.png` });
        const wide = await page.evaluate(() =>
          [
            ...document.querySelectorAll(
              ".view,.page,.page-head,.page-body,.posts,.button,.sections a",
            ),
          ]
            .filter((part) => part.scrollWidth > part.clientWidth + 1)
            .map((part) => part.className || part.textContent),
        );
        if (wide.length) console.log(`too wide: ${view} ${look} ${size}: ${wide.join(", ")}`);
      }
      await page.context().close();
    }
  }
}
if (wants("panel")) {
  const wide = { ...SIZES, narrow: { width: 900, height: 800 } };
  for (const size of Object.keys(wide)) {
    const page = await open(size === "phone" ? "phone" : "desktop");
    await page.setViewportSize(wide[size]);
    const check = (what, holds) => {
      console.log(`${holds ? "ok" : "FAILED"}: ${size}: ${what}`);
      if (!holds) process.exitCode = 1;
    };
    const shot = async (name) => {
      await settle(page);
      await page.screenshot({ path: `${out}/panel-${name}-${size}.png` });
      const over = await page.evaluate(() =>
        [...document.querySelectorAll(".view,.page,.page-head,.page-body,.beside,.button")]
          .filter((part) => part.scrollWidth > part.clientWidth + 1)
          .map((part) => part.className),
      );
      check(`${name}: nothing is too wide ${over}`, over.length === 0);
    };
    const toggle = page.locator(".agents-toggle");
    const list = page.locator(".dock-list");
    const hash = () => page.evaluate(() => location.hash);
    await page.goto(`http://127.0.0.1:${port}/#/channels/1`);
    await page.waitForTimeout(1200);
    await shot("closed");
    const composer = page.getByLabel("Write in #general");
    await composer.fill("half a thought");
    await toggle.click();
    await shot("open");
    const dock = await page.locator(".beside").boundingBox();
    const writing = await composer.boundingBox();
    if (size !== "phone") {
      check("the panel is beside the channel", dock.y === 0 && dock.x >= writing.x + writing.width);
    }
    await list.getByRole("link", { name: /kestrel/ }).click();
    await shot("agent");
    check("the address stays at the channel", (await hash()).startsWith("#/channels/1"));
    check("what was being written is kept", (await composer.inputValue()) === "half a thought");
    await page.locator(".beside .page-back").click();
    await settle(page);
    check("back leads to the list", (await list.count()) === 1);
    await list.getByRole("link", { name: /kestrel/ }).click();
    if (size === "phone") {
      await page.getByText("Tickets and working copy").click();
      await page.locator(".beside").getByRole("link", { name: /#2/ }).first().click();
    } else await page.locator(".posts").getByRole("link", { name: "#2" }).first().click();
    await shot("ticket");
    check("the ticket has the place alone", (await page.locator(".beside").count()) === 1);
    await page.locator(".beside .page-back").click();
    await settle(page);
    check("closing the ticket leads back to the agent", (await hash()).includes("agent=ag_2"));
    if (size === "desktop") {
      await page.locator(".split-list").getByRole("link", { name: "design" }).click();
      await settle(page);
      check("another channel keeps the agent", /channels\/(?!1\?).*agent=ag_2/.test(await hash()));
      await page.keyboard.press("Escape");
      await page.reload();
      await settle(page);
      check("the panel is open after a reload", (await list.count()) === 1);
      await toggle.click();
      await page.reload();
      await settle(page);
      check("and closed after a reload", (await page.locator(".beside").count()) === 0);
    }
    if (size === "phone") {
      await page.goto(`http://127.0.0.1:${port}/#/channels/1`);
      await page.reload();
      await settle(page);
      check("a phone starts at the channel", (await page.locator(".beside").count()) === 0);
    }
    await page.context().close();
  }
}
if (wants("archive")) {
  const wide = { ...SIZES, narrow: { width: 900, height: 800 } };
  for (const size of Object.keys(wide)) {
    const page = await open(size === "phone" ? "phone" : "desktop");
    await page.setViewportSize(wide[size]);
    const check = (what, holds) => {
      console.log(`${holds ? "ok" : "FAILED"}: ${size}: ${what}`);
      if (!holds) process.exitCode = 1;
    };
    const shot = async (name) => {
      await settle(page);
      await page.screenshot({ path: `${out}/archive-${name}-${size}.png` });
      const over = await page.evaluate(() =>
        [...document.querySelectorAll(".view,.page,.page-head,.page-body,.split-list,.button,h1")]
          .filter((part) => part.clientWidth > 0 && part.scrollWidth > part.clientWidth + 1)
          .map((part) => part.className || part.textContent),
      );
      check(`${name}: nothing is too wide or cut ${over}`, over.length === 0);
    };
    const named = async (when) => {
      const name = page.locator(".split-detail h1");
      const whole = await name.evaluate(
        (one) => one.clientWidth > 0 && one.scrollWidth <= one.clientWidth,
      );
      check(`the channel's name is whole, ${when}`, whole);
    };
    const back = async () => size === "phone" && (await page.locator(".page-back").click());
    const list = `http://127.0.0.1:${port}/#/channels`;
    await page.goto(list);
    await page.getByRole("link", { name: "design" }).click();
    await page.getByLabel("Write in #design").waitFor();
    await shot("in-bar-closed");
    await named("panel closed");
    const button = page.getByRole("button", { name: "Archive", exact: true });
    const toggle = page.locator(".agents-toggle");
    const [left, right] = [await button.boundingBox(), await toggle.boundingBox()];
    check("the toggle is to the right of Archive", right.x >= left.x + left.width);
    await toggle.click();
    await shot("in-bar-open");
    if (size !== "phone") await named("panel open");
    if (size === "phone") await page.getByRole("button", { name: "Close the agents" }).click();
    else await toggle.click();
    await back();
    await page.getByRole("button", { name: "in this list" }).click();
    check("the bar has no Archive then", (await button.count()) === 0);
    check(
      "general has none",
      (await page.getByRole("button", { name: "More for #general" }).count()) === 0,
    );
    await page.getByRole("button", { name: "More for #design" }).click();
    await shot("in-list");
    await page.getByRole("button", { name: "Archive #design" }).click();
    await settle(page);
    const row = page.locator(".split-list").getByRole("link", { name: "design" });
    check("it leaves the list", (await row.count()) === 0);
    await page.getByLabel("Show archived channels").check();
    await row.click();
    await page.getByRole("button", { name: "Open it again" }).waitFor();
    await shot("archived");
    await page.getByRole("button", { name: "Open it again" }).click();
    await page.getByLabel("Write in #design").waitFor();
    check("Open it again brings back the composer", true);
    await page.context().close();
  }
}
if (wants("checks")) {
  const page = await open("desktop");
  const engines = {
    engines: [
      { name: "first", version: "1", problem: null, offers: null },
      { name: "second", version: null, problem: "second is signed out.", offers: null },
    ],
  };
  const check = (what, holds) => {
    console.log(`${holds ? "ok" : "FAILED"}: ${what}`);
    if (!holds) process.exitCode = 1;
  };
  await page.goto(`http://127.0.0.1:${port}/#/settings`);
  await page.getByRole("button", { name: "One engine", exact: true }).click();
  await settle(page);
  const jobs = page.getByRole("group", { name: "Jobs", exact: true });
  const model = jobs.getByLabel("Model").first();
  const words = async (field) => (await field.locator("option").allTextContents()).join("|");
  await jobs.getByLabel("Engine").selectOption("second");
  check(
    "another engine brings its own models",
    (await words(model)) === "As set in second|Deep|Swift",
  );
  check("the other engine's model is not carried over", (await model.inputValue()) === "");
  await jobs.getByLabel("Engine").selectOption("first");
  check("the first engine's model is still there", (await model.inputValue()) === "maker/small");
  await model.selectOption("other/quick");
  await jobs.getByRole("button", { name: "Low Jobs" }).click();
  const low = page.getByRole("group", { name: "Low Jobs" }).getByLabel("Model");
  check("a part says what it takes", (await words(low)).startsWith("Same as other Jobs: Quick|"));
  await low.selectOption("maker/large");
  const checker = page.getByRole("group", { name: "Checker", exact: true });
  check(
    "a Checker like Low Jobs is said",
    /Low Jobs use this model too/.test(await checker.textContent()),
  );
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await page.getByText("Saved.").waitFor();
  await page.reload();
  await settle(page);
  check("what was saved is there after a reload", (await low.inputValue()) === "maker/large");
  await page.getByRole("button", { name: "Low Jobs: Same as other Jobs" }).click();
  check("a part is given up", (await low.count()) === 0);

  const sizes = () =>
    page.evaluate(() =>
      ["h1", ".quiet", ".chip", ".field-label"].map((part) =>
        Number.parseFloat(getComputedStyle(document.querySelector(`.mock-page ${part}`)).fontSize),
      ),
    );
  const before = await sizes();
  await page.getByRole("button", { name: "Larger", exact: true }).click();
  const after = await sizes();
  const shares = after.map((size, index) => size / before[index]);
  check(
    `all sizes grow alike, at once: ${shares.map((one) => one.toFixed(3))}`,
    shares.every((one) => Math.abs(one - 1.4 / 1.1) < 0.01),
  );
  await page.reload();
  await settle(page);
  check("the size is there after a reload", (await sizes())[0] === after[0]);

  await page.route("**/api/v1/engines", (route) => route.fulfill({ json: engines }));
  await page.getByRole("button", { name: "Two engines", exact: true }).click();
  await page.reload();
  await settle(page);
  check(
    "an engine that is not ready is said in its area",
    /Not ready: second is signed out/.test(await jobs.textContent()),
  );
}
await browser.close();
prototype.kill();
