import type { Locator } from "@playwright/test";
import { expect, type Page, test } from "./stand";

const REPO = "/work/repo";
const TWO = [
  {
    name: "one",
    version: "1.2",
    problem: null,
    offers: {
      models: [
        { name: "a/model:x", label: "Model X", group: "a", efforts: ["low", "high"] },
        { name: "a/tiny", label: "Tiny", group: "a", efforts: ["low"] },
        { name: "b/big", label: "Big", group: "b", efforts: [] },
      ],
      models_problem: null,
      efforts: ["low", "high"],
      subagent_model: true,
      subagent_effort: true,
    },
  },
  {
    name: "two",
    version: null,
    problem: "two is signed out: sign in on the machine",
    offers: {
      models: [],
      models_problem: "two did not list its models",
      efforts: ["some", "all"],
      subagent_model: true,
      subagent_effort: false,
    },
  },
];
const save = (page: Page | Locator) => page.getByRole("button", { name: "Save", exact: true });
const role = (page: Page, name: string) =>
  page.getByRole("group", { name: "Engines", exact: true }).getByLabel(name);
const card = (page: Page, name: string) => page.getByRole("region", { name, exact: true });

test("engines and upkeep are changed, and nothing else is sent", async ({ page, server }) => {
  const { workspace } = server;
  workspace.engines = TWO;
  await page.goto("/#/settings");
  await expect(page.getByText("Not ready: two is signed out")).toBeVisible();
  await expect(save(page)).toBeDisabled();
  await expect(role(page, "Operator").locator("option:checked")).toHaveText("Not set: one");
  await role(page, "Operator").selectOption("two");
  await page.getByLabel("Minutes a check may take").fill("90");
  const sent = page.waitForRequest((request) => request.method() === "PATCH");
  await save(page).click();
  expect((await sent).postDataJSON()).toEqual({
    version: "1",
    engines: { foreman: null, operator: "two", checker: null },
    check_minutes: 90,
  });
  await expect(page.getByText("Saved.")).toBeVisible();
  await expect(save(page)).toBeDisabled();
  await page.reload();
  await expect(role(page, "Operator")).toHaveValue("two");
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

test("a worksite gets its own engine and its own folders, and gives them up", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.engines = TWO;
  workspace.addWorksite(REPO);
  const other = { foreman: "one", operator: null, checker: null };
  workspace.setSettings({ worksite_engines: { "/work/other": other } });
  await page.goto("/#/settings");
  await expect(card(page, "/work/other")).toContainText("Foreman");
  await expect(card(page, "repo")).toContainText("Nothing is set for it alone.");

  await page.getByRole("button", { name: "Change repo" }).click();
  const dialog = page.getByRole("dialog", { name: "repo" });
  await dialog.getByLabel("Checker").first().selectOption("two");
  await dialog.getByLabel("Folder for working copies").fill("/big/copies");
  await dialog.getByLabel("Working copies have only some folders").check();
  await dialog.getByLabel("Folders besides the worksite's own").fill("libs/shared\n\n docs ");
  await save(dialog).click();
  await expect(dialog).toHaveCount(0);
  await expect(card(page, "repo")).toContainText("the worksite's own folder, libs/shared, docs");
  expect(workspace.settings.worksite_engines).toEqual({
    "/work/other": other,
    [REPO]: { foreman: null, operator: null, checker: "two" },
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

test("each engine has a model and an effort for each role", async ({ page, server }) => {
  const { workspace } = server;
  workspace.engines = TWO;
  const unset = { model: null, effort: null };
  const none = {
    foreman: unset,
    job_high: unset,
    job_default: unset,
    job_low: unset,
    checker: unset,
    summary: unset,
    subagents: unset,
  };
  const old = { ...none, foreman: { model: "gone", effort: "odd" } };
  workspace.setSettings({ models: { two: old } });
  await page.goto("/#/settings");
  const one = page.getByRole("group", { name: "Models for one" });
  const two = page.getByRole("group", { name: "Models for two" });
  const chosen = (label: string) => one.getByLabel(label).locator("option:checked");
  await expect(chosen("Job high model")).toHaveText("Not set");
  // What an engine cannot do is said, and has no field.
  await expect(two).toContainText("two cannot give subagents their own effort.");
  await expect(two.getByLabel("Subagents model")).toBeVisible();
  await expect(two.getByLabel("Subagents effort")).toHaveCount(0);
  await expect(two.getByLabel("Foreman effort").locator("option:checked")).toHaveText(
    "odd (not for this model)",
  );

  // What the file names and the engine does not list stays, and so does the reason for an empty list.
  await expect(two.getByLabel("Foreman model").locator("option:checked")).toHaveText(
    "gone (not in the list)",
  );
  await expect(two).toContainText("two did not list its models");

  await expect(one.getByLabel("Job default model").locator("optgroup")).toHaveCount(2);
  await one.getByLabel("Job default model").selectOption("Model X");
  await one.getByLabel("Job default effort").selectOption("low");
  await one.getByLabel("Job high effort").selectOption("high");
  // A level that sets nothing takes what the default one has. The other roles do not.
  await expect(chosen("Job low model")).toHaveText("Not set: Model X");
  await expect(chosen("Job low effort")).toHaveText("Not set: low");
  await expect(chosen("Channel summary model")).toHaveText("Not set: Model X");
  await expect(chosen("Checker effort")).toHaveText("Not set");
  // Only what the model takes can be chosen, also when the model comes from Job default.
  const efforts = (role: string) => one.getByLabel(`${role} effort`).locator("option");
  await one.getByLabel("Checker model").selectOption("Tiny");
  await expect(efforts("Checker")).toHaveText(["Not set", "low"]);
  await one.getByLabel("Checker model").selectOption("Big");
  await expect(efforts("Checker")).toHaveText(["Not set"]);
  await expect(efforts("Job low")).toHaveText(["Not set: low", "low", "high"]);
  const sent = page.waitForRequest((request) => request.method() === "PATCH");
  await save(page).click();
  const mine = {
    ...none,
    job_high: { model: null, effort: "high" },
    job_default: { model: "a/model:x", effort: "low" },
    checker: { model: "b/big", effort: null },
  };
  expect((await sent).postDataJSON()).toEqual({
    version: "2",
    models: { one: mine, two: old },
  });
  await page.reload();
  await expect(one.getByLabel("Job default model")).toHaveValue("a/model:x");
});

test("a worksite has its own models, and shows what holds without them", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.engines = TWO;
  workspace.addWorksite(REPO);
  await page.goto("/#/settings");
  await page
    .getByRole("group", { name: "Models for one" })
    .getByLabel("Job low model")
    .selectOption("Tiny");
  await save(page).click();
  await expect(page.getByText("Saved.")).toBeVisible();

  await page.getByRole("button", { name: "Change repo" }).click();
  const dialog = page.getByRole("dialog", { name: "repo" });
  await dialog.getByText("Models for one").click();
  const model = (who: string) => dialog.getByLabel(`${who} model`).first();
  await model("Job default").selectOption("Model X");
  await expect(model("Job high").locator("option:checked")).toHaveText("Not set: Model X");
  await expect(model("Job low").locator("option:checked")).toHaveText("Not set: Tiny");
  await dialog.getByLabel("Job default effort").first().selectOption("high");
  await save(dialog).click();
  await expect(dialog).toHaveCount(0);
  await expect(card(page, "repo")).toContainText("Job default on one");
  await expect(card(page, "repo")).toContainText("a/model:x, effort high");
  expect(workspace.settings.worksite_models[REPO]?.one?.job_default).toEqual({
    model: "a/model:x",
    effort: "high",
  });
});

test("a change made in the file meanwhile is shown and not written over", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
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

  // The same in the form of a worksite, which stays open with what was written in it.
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
  workspace.addWorksite(REPO);
  workspace.setSettings({
    port: 7000,
    hosts: ["job.example.net"],
    setup: { [REPO]: "pnpm install" },
    waits_for_restart: ["port"],
  });
  await page.goto("/#/settings");
  const file = page.getByRole("region", { name: "Only in the file" });
  await expect(file).toContainText("/home/me/.config/hopper/settings.json");
  await expect(file).toContainText("7000");
  await expect(file).toContainText("job.example.net");
  await expect(file.getByRole("textbox")).toHaveCount(0);
  await expect(card(page, "repo")).toContainText("pnpm install");
  await expect(page.getByText("Restart Hopper for the new port to count.")).toBeVisible();
});

test("a file that is broken is said, and nothing can be changed", async ({ page, server }) => {
  server.workspace.addWorksite(REPO);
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
  workspace.addWorksite(REPO);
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
