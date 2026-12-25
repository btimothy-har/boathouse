import type { Locator } from "@playwright/test";
import { expect, type Page, test } from "./stand";

const REPO = "/work/repo";
const TWO = [
  { name: "one", version: "1.2", problem: null },
  { name: "two", version: null, problem: "two is signed out: sign in on the machine" },
];
const save = (page: Page | Locator) => page.getByRole("button", { name: "Save", exact: true });
const card = (page: Page, name: string) => page.getByRole("region", { name, exact: true });

test("engines and upkeep are changed, and nothing else is sent", async ({ page, server }) => {
  const { workspace } = server;
  workspace.engines = TWO;
  await page.goto("/#/settings");
  await expect(page.getByText("Not ready: two is signed out")).toBeVisible();
  await expect(save(page)).toBeDisabled();
  await expect(page.getByLabel("Skipper").locator("option:checked")).toHaveText("Not set: one");
  await page.getByLabel("Skipper").selectOption("two");
  await page.getByLabel("Minutes a check may take").fill("90");
  const sent = page.waitForRequest((request) => request.method() === "PATCH");
  await save(page).click();
  expect((await sent).postDataJSON()).toEqual({
    version: "1",
    engines: { dockmaster: null, skipper: "two", checker: null },
    check_minutes: 90,
  });
  await expect(page.getByText("Saved.")).toBeVisible();
  await expect(save(page)).toBeDisabled();
  await page.reload();
  await expect(page.getByLabel("Skipper")).toHaveValue("two");
  await expect(page.getByLabel("Minutes a check may take")).toHaveValue("90");
});

test("a number that makes no sense is not sent", async ({ page, server }) => {
  await page.goto("/#/settings");
  for (const wrong of ["", "0", "1.5"]) {
    await page.getByLabel("Minutes a check may take").fill(wrong);
    await save(page).click();
  }
  await expect(page.getByLabel("Minutes a check may take")).toBeFocused();
  expect(server.calls).not.toContain("PATCH /api/v1/settings");
});

test("a place gets its own engine and its own folders, and gives them up", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.engines = TWO;
  workspace.addPlace(REPO);
  const other = { dockmaster: "one", skipper: null, checker: null };
  workspace.setSettings({ place_engines: { "/work/other": other } });
  await page.goto("/#/settings");
  await expect(card(page, "/work/other")).toContainText("Dockmaster");
  await expect(card(page, "repo")).toContainText("Nothing is set for it alone.");

  await page.getByRole("button", { name: "Change repo" }).click();
  const dialog = page.getByRole("dialog", { name: "repo" });
  await dialog.getByLabel("Checker").selectOption("two");
  await dialog.getByLabel("Folder for working copies").fill("/big/copies");
  await dialog.getByLabel("Working copies have only some folders").check();
  await dialog.getByLabel("Folders besides the place's own").fill("libs/shared\n\n docs ");
  await save(dialog).click();
  await expect(dialog).toHaveCount(0);
  await expect(card(page, "repo")).toContainText("the place's own folder, libs/shared, docs");
  expect(workspace.settings.place_engines).toEqual({
    "/work/other": other,
    [REPO]: { dockmaster: null, skipper: null, checker: "two" },
  });
  expect(workspace.settings.copies).toEqual({
    [REPO]: { folder: "/big/copies", only: ["libs/shared", "docs"] },
  });

  await page.getByRole("button", { name: "Change repo" }).click();
  await dialog.getByLabel("Folder for working copies").fill("");
  await dialog.getByLabel("Working copies have only some folders").uncheck();
  await save(dialog).click();
  await expect(dialog).toHaveCount(0);
  expect(workspace.settings.copies).toEqual({ [REPO]: { folder: null, only: null } });
});

test("a change made in the file meanwhile is shown and not written over", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  await page.goto("/#/settings");
  const backups = page.getByLabel("Daily backups to keep");
  await backups.fill("3");
  workspace.setSettings({ backups: 5 });
  await save(page).click();
  await expect(page.getByRole("alert")).toContainText("changed meanwhile");
  await expect(backups).toHaveValue("5");
  expect(workspace.settings.backups).toBe(5);
  await backups.fill("3");
  await save(page).click();
  await expect(page.getByText("Saved.")).toBeVisible();
  expect(workspace.settings.backups).toBe(3);

  // The same in the form of a place, which stays open with what was written in it.
  await page.getByRole("button", { name: "Change repo" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Folder for working copies").fill("/mine");
  workspace.setSettings({ copies: { [REPO]: { folder: "/theirs", only: null } } });
  for (let n = 0; n < 2; n += 1) {
    await save(dialog).click();
    await expect(dialog.getByRole("alert")).toContainText("changed meanwhile");
  }
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(card(page, "repo")).toContainText("/theirs");
});

test("what only the file can change is shown, with where it is", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.setSettings({
    port: 7000,
    hosts: ["boat.example.net"],
    setup: { [REPO]: "pnpm install" },
    waits_for_restart: ["port"],
  });
  await page.goto("/#/settings");
  const file = page.getByRole("region", { name: "Only in the file" });
  await expect(file).toContainText("/home/me/.config/boathouse/settings.json");
  await expect(file).toContainText("7000");
  await expect(file).toContainText("boat.example.net");
  await expect(file.getByRole("textbox")).toHaveCount(0);
  await expect(card(page, "repo")).toContainText("pnpm install");
  await expect(page.getByText("Restart Boathouse for the new port to count.")).toBeVisible();
});

test("a file that is broken is said, and nothing can be changed", async ({ page, server }) => {
  server.workspace.addPlace(REPO);
  server.workspace.setSettings({ problem: "read settings.json: expected a comma" });
  await page.goto("/#/settings");
  await expect(page.getByRole("alert")).toContainText("expected a comma");
  await expect(page.getByLabel("Daily backups to keep")).toBeDisabled();
  await expect(page.getByRole("button", { name: "Change repo" })).toBeDisabled();
});

test("a visit later shows what the file says by then", async ({ page, server }) => {
  await page.goto("/#/settings");
  const backups = page.getByLabel("Daily backups to keep");
  await expect(backups).toHaveValue("7");
  await page.getByRole("link", { name: "Board", exact: true }).click();
  server.workspace.setSettings({ backups: 2 });
  await page.getByRole("link", { name: "Settings", exact: true }).click();
  await expect(backups).toHaveValue("2");
});

test("nothing is wider than the screen", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.engines = TWO;
  workspace.setSettings({
    file: `/home/${"long".repeat(30)}/settings.json`,
    copies: { [REPO]: { folder: `/${"deep".repeat(30)}`, only: null } },
  });
  await page.goto("/#/settings");
  await expect(card(page, "repo")).toContainText("deep");
  const wide = await page.evaluate(() => {
    const body = document.querySelector(".page-body");
    return body ? body.scrollWidth - body.clientWidth : -1;
  });
  expect(wide).toBe(0);
});
