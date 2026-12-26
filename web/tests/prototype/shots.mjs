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

/** Says whether something holds, and fails the run when it does not. */
const checker = (where) => (what, holds) => {
  console.log(`${holds ? "ok" : "FAILED"}: ${where}: ${what}`);
  if (!holds) process.exitCode = 1;
};
const tooWide = (page) =>
  page.evaluate(() =>
    [...document.querySelectorAll(".view,.page,.page-head,.page-body,.beside,.button,h1")]
      .filter((part) => part.checkVisibility() && part.scrollWidth > part.clientWidth + 1)
      .map((part) => part.className || part.textContent),
  );
const at = (hash) => `http://127.0.0.1:${port}/${hash}`;
const names = async (field) => (await field.locator("option").allTextContents()).join("|");

if (wants("settings")) {
  const states = ["Nothing set", "One engine", "Two engines", "Low not set", "A worksite differs"];
  const splits = {
    "4 tabs": ["agents", "worksites", "look", "upkeep"],
    "6 tabs": ["foreman", "jobs", "checker", "worksites", "look", "upkeep"],
  };
  for (const size of Object.keys(SIZES)) {
    const page = await open(size);
    const check = checker(size);
    await page.goto(at("#/settings"));
    for (const [split, tabs] of Object.entries(splits)) {
      await page.getByRole("button", { name: split }).click();
      const short = split.replace(" ", "-");
      for (const state of states) {
        await page.getByRole("button", { name: state, exact: true }).click();
        const counts = [];
        for (const tab of tabs) {
          await page.goto(at(`#/settings/${tab}`));
          await settle(page);
          counts.push(`${tab} ${await pickers(page, ".settings")}`);
          const wide = await tooWide(page);
          if (wide.length) check(`${split} ${tab}: too wide ${wide}`, false);
          const shows =
            state === "Two engines" ||
            (split === "4 tabs" && tab === "agents") ||
            (tab === "worksites" && state === "A worksite differs");
          if (shows) {
            await whole(
              page,
              `settings-${short}-${tab}-${state.replaceAll(" ", "-")}-${size}`,
              size,
            );
          }
        }
        console.log(`${size} ${split}, ${state}: ${counts.join(", ")} pickers`);
      }
    }
    await page.goto(at("#/settings/worksites"));
    await page.getByRole("button", { name: "Change Field notes" }).click();
    await settle(page);
    console.log(`${size} dialog of a worksite: ${await pickers(page, ".dialog")} pickers`);
    await page.screenshot({ path: `${out}/settings-worksite-dialog-${size}.png` });
    await page.context().close();
  }
}

if (wants("checks")) {
  const page = await open("desktop");
  const check = checker("settings");
  const saveButton = page.getByRole("button", { name: "Save", exact: true });
  const tab = (name) => page.locator(".settings-tabs").getByRole("link", { name });
  await page.goto(at("#/settings"));
  await page.getByRole("button", { name: "Two engines", exact: true }).click();
  await settle(page);
  const jobs = page.getByRole("group", { name: "Jobs", exact: true });
  const low = jobs.getByLabel("Low model");
  check("nothing to save at first", (await saveButton.count()) === 0);
  await jobs.getByLabel("Default model").selectOption("swift");
  check("a level leaves the others alone", (await low.inputValue()) === "swift");
  await low.selectOption("");
  const empty = await low.locator("option:checked").textContent();
  check(`an unset level borrows from no other: ${empty}`, empty === "As set in second");
  await jobs.getByLabel("Engine").selectOption("first");
  check(
    "another engine brings its own models",
    (await names(low)) === "As set in first|Large|Small|Quick",
  );
  await jobs.getByLabel("Engine").selectOption("second");
  await tab("Upkeep").click();
  check(
    "the tab has an address",
    (await page.evaluate(() => location.hash)) === "#/settings/upkeep",
  );
  const backups = page.getByLabel("Daily backups to keep");
  await backups.fill("");
  await tab("Look").click();
  await saveButton.click();
  await page.getByRole("alert").waitFor();
  await settle(page);
  check("a wrong number is said, on its tab", await backups.isVisible());
  await backups.fill("3");
  check("the reason goes once it is put right", (await page.getByRole("alert").count()) === 0);
  check("both tabs are marked", (await page.locator(".settings-dot").count()) === 2);
  await page.screenshot({ path: `${out}/settings-not-saved-desktop.png` });
  await saveButton.click();
  await page.getByText("Saved.").waitFor();
  await page.goto(at("#/settings/agents"));
  await page.reload();
  await settle(page);
  check(
    "what was set on one tab is saved from another",
    (await jobs.getByLabel("Default model").inputValue()) === "swift",
  );
  await tab("Upkeep").click();
  check("and so is the number", (await backups.inputValue()) === "3");
  await tab("Agents").click();
  await jobs.getByLabel("High effort").selectOption("low");
  await page.getByRole("button", { name: "Discard" }).click();
  check("discard gives it up", (await jobs.getByLabel("High effort").inputValue()) === "max");
  const text = await page.locator("body").textContent();
  check("the Checker's note is gone", !/checks its own work|use this model too/.test(text));
  await page.getByRole("button", { name: "One engine", exact: true }).click();
  await jobs.getByLabel("High model").selectOption("maker/small");
  await page.getByRole("button", { name: "6 tabs" }).click();
  await page.goto(at("#/settings/jobs"));
  check("6 tabs: a role has a page", await jobs.isVisible());
  await page.goto(at("#/settings/nowhere"));
  await settle(page);
  check(
    "an address that is not there says so",
    await page.getByText("There is no page").isVisible(),
  );
}

if (wants("panel")) {
  const wide = { ...SIZES, narrow: { width: 900, height: 800 } };
  for (const size of Object.keys(wide)) {
    const page = await open(size === "phone" ? "phone" : "desktop");
    await page.setViewportSize(wide[size]);
    const check = checker(size);
    const shot = async (name) => {
      await settle(page);
      await page.screenshot({ path: `${out}/${name}-${size}.png` });
      const over = await tooWide(page);
      check(`${name}: nothing is too wide or cut ${over}`, over.length === 0);
    };
    const toggle = page.locator(".agents-toggle");
    const list = page.locator(".dock-list");
    const stuck = async () => (await toggle.locator(".unread").allTextContents()).join("");
    const groups = () => list.locator(".worksite-name").allTextContents();
    const seen = async () => (await groups()).join();
    const close = () => page.getByRole("button", { name: "Close the agents" }).click();

    await page.goto(at("#/channels"));
    await page.locator(".split-list").getByRole("link", { name: "design" }).click();
    await page.getByLabel("Write in #design").waitFor();
    await shot("panel-closed");
    check(
      "the bar has no Archive",
      (await page.getByRole("button", { name: "Archive", exact: true }).count()) === 0,
    );
    await toggle.click();
    await shot("panel-open");
    check("only the worksite of the channel", (await seen()) === "Tea shop");
    check("no worksite is added there", (await list.getByText("Add a worksite").count()) === 0);
    await list.getByRole("link", { name: /kestrel/ }).click();
    await shot("panel-agent");
    await page.locator(".beside .page-back").click();
    await settle(page);
    check("back leads to the list", (await list.count()) === 1);
    await close();

    const channel = page.locator(".split-list").getByRole("link", { name: "ideas" });
    if (size === "phone") await page.locator(".page-back").click();
    await channel.click();
    await page.getByLabel("Write in #ideas").waitFor();
    await settle(page);
    check("a worksite without agents has no number", (await stuck()).trim() === "");
    await toggle.click();
    await settle(page);
    check("the other worksite in the other's channel", (await seen()) === "Field notes");
    await close();

    await page.goto(at("#/board?worksite=%2Fwork%2Ftea-shop"));
    await settle(page);
    check("the board says how many are stuck", (await stuck()).includes("1"));
    await shot("board-closed");
    await toggle.click();
    await shot("board-open");
    check("only the worksite of the board", (await seen()) === "Tea shop");
    await list.getByRole("link", { name: /swift/ }).click();
    await shot("board-agent");
    check("the board stays", (await page.evaluate(() => location.hash)).startsWith("#/board"));
    if (size !== "phone") {
      await page
        .locator(".board-main")
        .getByRole("link", { name: /Search by kind/ })
        .click();
      await shot("board-ticket");
      check("a ticket has the place alone", (await page.locator(".beside").count()) === 1);
      await page.locator(".beside .page-back").click();
      await settle(page);
      check("and gives it back", await page.locator(".beside .tabs").isVisible());
    }
    await page.locator(".beside .page-back").click();
    await settle(page);
    check("back leads to the list on the board", (await list.count()) === 1);
    await close();
    await page.goto(at("#/board"));
    await settle(page);
    await toggle.click();
    await settle(page);
    check("every worksite on a board of all", (await seen()) === "Tea shop,Field notes");
    await close();

    if (size === "phone") {
      await page.goto(at("#/channels"));
      check(
        "a phone keeps its tab",
        await page.locator(".sections").getByText("Agents").isVisible(),
      );
    }
    await page.goto(at("#/channels"));
    await page.getByRole("button", { name: "More for #design" }).click();
    await shot("archive");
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
await browser.close();
prototype.kill();
