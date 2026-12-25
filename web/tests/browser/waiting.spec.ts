import { expect, type Page, test } from "./stand";
import { DOCKMASTER, SKIPPER } from "./workspace";

const REPO = "/work/repo";
const card = (page: Page, name: string) => page.getByRole("region", { name });
const badge = (page: Page) => page.getByRole("link", { name: /^Waiting/ });

test("a question is answered where it is listed, and its asker hears of it", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, DOCKMASTER);
  const { conversation_id } = workspace.file({ place: REPO, title: "Queue", body: "Why." });
  await page.goto("/#/waiting");
  await expect(page.getByText("Nothing waits for you")).toBeVisible();
  await expect.poll(() => server.feeds.size).toBe(1);

  workspace.ask(conversation_id, "Which order?", DOCKMASTER);
  const second = workspace.ask(conversation_id, "And **how many**?", DOCKMASTER);
  await expect(badge(page)).toContainText("2 waiting for you");
  // One answer goes to both, so there is one place to write it.
  await expect(card(page, "Asked in #1 Queue")).toContainText("Which order?");
  await expect(card(page, "Asked in #1 Queue")).toContainText("how many");
  await page.getByRole("textbox", { name: "Answer in #1 Queue" }).fill("Newest first, ten.");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.getByText("Nothing waits for you")).toBeVisible();
  await expect(badge(page)).not.toContainText("waiting for you");
  expect(second.ask?.state).toBe("answered");

  await page.goto(`/#/channels/${conversation_id}`);
  await expect(page.getByText("You answered")).toHaveCount(2);
  await expect(page.getByRole("list", { name: "Who has seen it" })).toHaveText(
    "Dockmaster has not seen it yet",
  );
});

test("an open question shows in its conversation until its agent is closed", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, SKIPPER);
  const { conversation_id } = workspace.file({ place: REPO, title: "Queue", body: "Why." });
  workspace.ask(conversation_id, "Shall I go on?", SKIPPER);
  await page.goto(`/#/channels/${conversation_id}`);
  await expect(page.getByText("Waits for the Dockmaster")).toBeVisible();
  // Its Dockmaster answers it, so the person is not asked to.
  await expect(badge(page)).not.toContainText("waiting for you");
  await expect.poll(() => server.feeds.size).toBe(1);
  await page.evaluate(() => fetch("/api/v1/agents/ag_1/close", { method: "POST" }));
  await expect(page.getByText("Not needed any more")).toBeVisible();
});

test("a question without a ticket is answered there, and leads to its agent", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  const line = workspace.addAgent(REPO, DOCKMASTER);
  const post = workspace.ask(line, "Which first?", DOCKMASTER);
  await page.goto("/#/waiting");
  const asked = card(page, "Asked in Dockmaster");
  await expect(asked.getByRole("link", { name: "Dockmaster" })).toHaveAttribute(
    "href",
    /^#\/agents\/ag_/,
  );
  await asked.getByRole("textbox", { name: "Answer Dockmaster" }).fill("The queue.");
  await asked.getByRole("button", { name: "Send" }).click();
  await expect(page.getByText("Nothing waits for you")).toBeVisible();
  expect(post.ask?.state).toBe("answered");
});

test("a held plan is answered where it is listed", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, SKIPPER);
  workspace.file({ place: REPO, title: "Fix it", body: "Why." });
  workspace.act(REPO, 1, { action: "promote" });
  workspace.act(REPO, 1, { action: "claim" }, SKIPPER);
  const plan = workspace.addPlan(REPO, SKIPPER);
  await page.goto("/#/waiting");
  await expect(card(page, "kestrel waits")).toBeVisible();
  await expect.poll(() => server.feeds.size).toBe(1);

  workspace.setPlan(plan.id, {
    stage: "held",
    hold: 1,
    because: { kind: "check_failed", why: "The Checker took too long." },
  });
  const held = card(page, "The plan of kestrel waits");
  await expect(held).toContainText("Step 1 of 1: Show the queue in order");
  await expect(held).toContainText("The Checker took too long.");
  // It waits for one thing, not for two.
  await expect(badge(page)).toContainText("1 waiting for you");
  await held.getByRole("button", { name: "Let it through unchecked" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Let it through unchecked" }).click();
  await expect(held).toHaveCount(0);
  expect(plan.stage).toBe("finished");
});

test("agents that cannot go on are listed, and lead to their page", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, DOCKMASTER);
  workspace.addAgent(REPO, SKIPPER);
  workspace.file({ place: REPO, title: "Fix it", body: "Why." });
  workspace.act(REPO, 1, { action: "promote" });
  workspace.act(REPO, 1, { action: "claim" }, SKIPPER);
  workspace.setState("ag_2", { state: "failed", line: "The sign-in ran out." });
  await page.goto("/#/waiting");
  await expect(badge(page)).toContainText("2 waiting for you");
  await expect(card(page, "Dockmaster waits")).toContainText("The sign-in ran out.");
  await expect(card(page, "kestrel waits")).toContainText("Stopped with open work");
  await expect(card(page, "kestrel waits")).toContainText("#1 Fix it");
  await card(page, "kestrel waits").getByRole("link", { name: "kestrel" }).click();
  await expect(page.getByRole("heading", { level: 1 }).last()).toHaveText("kestrel");
});

test("a long question is no wider than its screen", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addPlace(REPO, "a-place-with-quite-a-long-name-to-show");
  const line = workspace.addAgent(REPO, SKIPPER);
  workspace.ask(line, `${"long".repeat(80)}\n\n    ${"code ".repeat(60)}`, SKIPPER);
  workspace.setState("ag_1", { state: "blocked", on: "question", line: "wide".repeat(80) });
  await page.goto("/#/waiting");
  await expect(card(page, "kestrel waits")).toBeVisible();
  const wide = await page.evaluate(() =>
    [...document.querySelectorAll(".page, .page-body, .waiting, .waiting-card")]
      .filter((part) => part.scrollWidth > part.clientWidth + 1)
      .map((part) => part.className),
  );
  expect(wide).toEqual([]);
});
