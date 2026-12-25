import { expect, type Page, test } from "./stand";
import { FOREMAN, OPERATOR } from "./workspace";

const REPO = "/work/repo";
const heading = (page: Page) => page.getByRole("heading", { level: 1 }).last();
const about = (page: Page) => page.getByRole("region", { name: "About this agent" });
const entries = (page: Page) =>
  page.getByRole("list", { name: "Session", exact: true }).locator(":scope > li");

test("a floor is opened, and then a job", async ({ page, server }) => {
  server.workspace.addPlace(REPO);
  await page.goto("/#/agents");
  await page.getByRole("button", { name: "Start a Foreman" }).click();
  await expect(page.getByRole("dialog")).toContainText("Start a Foreman in ");
  await page.getByRole("button", { name: "Open", exact: true }).click();
  await expect(heading(page)).toHaveText("Foreman");
  await expect(about(page)).toContainText("Starting");
  await page.goto("/#/agents");
  await expect(page.getByRole("button", { name: "Start a Foreman" })).toHaveCount(0);
  await page.getByRole("button", { name: "Open a job" }).click();
  await page.getByLabel("Name").fill("heron");
  await page.getByLabel("Level").selectOption("high");
  await page.getByRole("button", { name: "Open", exact: true }).click();
  await expect(heading(page)).toHaveText("heron");
  await about(page).getByText("Tickets and working copy").click();
  await expect(about(page)).toContainText("job/heron");
  await page.goto("/#/agents");
  await expect(page.getByRole("link", { name: "heron" })).toContainText("high");
});

test("a session is read as it happens, with what a call gave folded into it", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, OPERATOR);
  const { transcript } = workspace.agent("ag_1");
  const at = Date.now();
  for (let n = 1; n <= 250; n += 1) transcript.push({ kind: "said", at, text: `line ${n}` });
  await page.goto("/#/agents/ag_1");
  await expect(page.getByText("line 250", { exact: true })).toBeInViewport();
  await expect(entries(page)).toHaveCount(200);
  await page.getByRole("button", { name: "Show earlier entries" }).click();
  await expect(entries(page)).toHaveCount(250);

  transcript.push({ kind: "called", at, call: "c1", tool: "shell", arguments: { run: "ls" } });
  await expect(entries(page).last()).toContainText("no answer yet");
  transcript.push({ kind: "returned", at, call: "c1", text: "README.md", failed: false });
  await expect(entries(page).last()).toContainText("done");
  await expect(entries(page)).toHaveCount(251);
  await expect(page.getByText("README.md")).toBeHidden();
  await entries(page).last().getByText("shell").click();
  await expect(page.getByText("README.md")).toBeVisible();
});

test("a channel shows what its Foreman does, and stops it", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  await page.goto("/#/channels/1");
  await page.getByRole("button", { name: "Start a Foreman" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Open" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  const floor = page.getByRole("region", { name: "Floor", exact: true });
  await expect(floor).toContainText("Starting");
  await expect(page).toHaveURL(/channels\/1$/);
  const stop = page.getByRole("button", { name: "Stop", exact: true });
  await expect(stop).toHaveCount(0);

  await expect.poll(() => server.feeds.size).toBe(1);
  workspace.setState("ag_1", { state: "working" });
  await expect(floor).toContainText("Working");
  await page.getByRole("textbox", { name: "Write in #general" }).fill("Later is fine.");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.getByRole("list", { name: "Posts" })).toContainText("Later is fine.");
  expect(workspace.agent("ag_1").asked).toEqual([]);
  await stop.click();
  await expect(floor).toContainText("Turn ended");
  await expect(stop).toHaveCount(0);
  expect(workspace.agent("ag_1").asked).toEqual(["stop"]);
});

test("an agent is stopped, restarted and closed", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, OPERATOR);
  workspace.setState("ag_1", { state: "working" });
  await page.goto("/#/agents/ag_1");
  await expect(about(page)).toContainText("Working");
  await expect(about(page).getByText("hopper open kestrel", { exact: true })).toBeVisible();

  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(about(page)).toContainText("Turn ended");
  await expect(page.getByRole("button", { name: "Stop", exact: true })).toHaveCount(0);
  await page.getByRole("button", { name: "Restart" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Restart" }).click();
  await expect(about(page)).toContainText("Starting");
  expect(workspace.agent("ag_1").asked).toEqual(["stop", "restart"]);

  await about(page).getByRole("button", { name: "Close" }).click();
  await expect(page.getByRole("dialog")).toContainText("saved as a patch first");
  await page.getByRole("dialog").getByRole("button", { name: "Close" }).click();
  await expect(about(page)).toContainText("Everything was committed.");
  await expect(page.getByRole("textbox")).toHaveCount(0);
  await page.goto("/#/agents");
  await expect(page.getByRole("link", { name: /kestrel/ })).toHaveCount(0);
  await page.getByLabel("Show closed agents").check();
  await expect(page.getByRole("link", { name: /kestrel/ })).toContainText("Closed");
});

test("a stop whose answer got lost is no trouble once the turn has ended", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, OPERATOR);
  workspace.setState("ag_1", { state: "working" });
  await page.goto("/#/agents/ag_1");
  await expect.poll(() => server.feeds.size).toBe(1);
  server.loseNextAnswer = true;
  const lost = page.waitForEvent("requestfailed");
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await lost;
  await expect(about(page)).toContainText("Turn ended");
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("an agent that waits at its terminal is seen and answered there", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, OPERATOR);
  await page.goto("/#/agents");
  await expect.poll(() => server.feeds.size).toBe(1);
  workspace.setState("ag_1", { state: "blocked", on: "permission", line: "Run make?" });
  const row = page.getByRole("link", { name: /kestrel/ });
  await expect(row).toContainText("Waits for you");
  await row.click();
  await expect(about(page)).toContainText("It asks for permission at its terminal. Run make?");
  workspace.agent("ag_1").screen = "Run make?\n> Yes\n  No";
  await page.getByRole("button", { name: "Terminal" }).click();
  await expect(page.getByRole("region", { name: "Terminal screen" })).toContainText("> Yes");
  await page.getByRole("button", { name: "Press Down" }).click();
  await page.getByRole("button", { name: "Press Enter" }).click();
  await expect.poll(() => workspace.agent("ag_1").asked).toEqual(["down", "enter"]);
});

test("an agent that stopped with a ticket in hand says so", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, OPERATOR);
  workspace.file({ place: REPO, title: "Fix it", body: "Why." });
  workspace.act(REPO, 1, { action: "promote" });
  workspace.act(REPO, 1, { action: "claim" }, OPERATOR);
  await page.goto("/#/agents");
  const row = page.getByRole("link", { name: /kestrel/ });
  await expect(row).toContainText("#1");
  await expect(row).toContainText("Stopped with open work");
});

test("a ticket is assigned to a job, unless somebody took it meanwhile", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, FOREMAN);
  workspace.addAgent(REPO, OPERATOR);
  workspace.file({ place: REPO, title: "Fix it", body: "Why." });
  await page.goto(`/#/tickets/1?place=${encodeURIComponent(REPO)}`);
  await expect(page.getByRole("button", { name: "Make ready" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Assign" })).toHaveCount(0);
  workspace.act(REPO, 1, { action: "promote" });
  await page.getByRole("button", { name: "Assign" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Job").selectOption("kestrel");
  await expect(dialog.getByRole("option")).toHaveText(["Choose one", "kestrel"]);
  workspace.act(REPO, 1, { action: "claim" }, FOREMAN);
  await dialog.getByRole("button", { name: "Assign" }).click();
  await expect(dialog.getByRole("alert")).toContainText("Somebody else holds this ticket now");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await page.getByRole("button", { name: "Assign" }).click();
  await dialog.getByLabel("Job").selectOption("kestrel");
  await dialog.getByRole("button", { name: "Assign" }).click();
  await expect(dialog).toHaveCount(0);
  expect(workspace.tickets[0]?.assigned_to?.name).toBe("kestrel");
});

test("an assignment whose answer got lost is made once", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, OPERATOR);
  workspace.file({ place: REPO, title: "Fix it", body: "Why." });
  workspace.act(REPO, 1, { action: "promote" });
  await page.goto(`/#/tickets/1?place=${encodeURIComponent(REPO)}`);
  await page.getByRole("button", { name: "Assign" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Job").selectOption("kestrel");
  await dialog.getByLabel(/^What to say/).fill("Mind the tests.");
  server.loseNextAnswer = true;
  await dialog.getByRole("button", { name: "Assign" }).click();
  await expect(dialog.getByRole("alert")).toBeVisible();
  await dialog.getByRole("button", { name: "Assign" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByText("Mind the tests.")).toHaveCount(1);
});

test("a Foreman's notes are read on its page, and struck ones when asked for", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, OPERATOR);
  workspace.addAgent(REPO, FOREMAN);
  workspace.note("ag_2", "Old way.", { struck_at: Date.now(), struck_reason: "replaced" });
  workspace.note("ag_2", "Ask before merging.", { standing_rule: true, evidence: "It said so." });
  await page.goto("/#/agents/ag_1");
  await expect(about(page)).toContainText("Idle");
  await expect(page.getByRole("button", { name: "Notes" })).toHaveCount(0);
  await page.goto("/#/agents/ag_2");
  await page.getByRole("button", { name: "Notes" }).click();
  const notes = page.getByRole("list", { name: "Notes" }).getByRole("listitem");
  await expect(notes).toHaveCount(1);
  await expect(notes).toContainText("S2 Standing rule");
  await expect.poll(() => server.feeds.size).toBe(1);
  workspace.note("ag_2", "The newest one.");
  await expect(notes.first()).toContainText("The newest one.");
  await page.getByLabel("Show struck notes").check();
  await expect(notes).toHaveCount(3);
  await expect(notes.last()).toContainText("replaced");
});

test("no page of an agent is wider than its screen", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, OPERATOR);
  const long = "wide".repeat(100);
  const kept = workspace.agent("ag_1");
  kept.screen = long;
  kept.transcript.push(
    { kind: "told", at: null, text: "Look at `this`." },
    { kind: "called", at: Date.now(), call: "c", tool: "shell", arguments: { run: long } },
    { kind: "failed", at: null, text: long },
  );
  workspace.setState("ag_1", { state: "failed", line: long });
  await page.goto("/#/agents/ag_1");
  await expect(entries(page)).toHaveCount(3);
  for (const name of ["Session", "Terminal"]) {
    await page.getByRole("button", { name, exact: true }).click();
    const wide = await page.evaluate(() =>
      [...document.querySelectorAll(".page, .session, .session-about, .from-the-end, .view")]
        .filter((part) => part.scrollWidth > part.clientWidth + 1)
        .map((part) => part.className),
    );
    expect(wide, name).toEqual([]);
  }
});
