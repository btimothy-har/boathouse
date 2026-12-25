import { expect, type Page, test } from "./stand";
import { FOREMAN, OPERATOR } from "./workspace";

const REPO = "/work/repo";
const section = (page: Page, name: string) =>
  page.getByRole("link", { name: new RegExp(`^${name}`) });
const posts = (page: Page) => page.getByRole("list", { name: "Posts" }).getByRole("listitem");

test("a question in a channel marks the channel until it is answered there", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, FOREMAN);
  await page.goto("/#/channels");
  const row = page.getByRole("link", { name: /general/ });
  await expect(row).toBeVisible();
  await expect(row).not.toContainText("needs you");
  await expect.poll(() => server.feeds.size).toBe(1);

  const asked = workspace.ask(1, "Which order?", FOREMAN);
  await expect(row).toContainText("needs you");
  await expect(section(page, "Channels")).toContainText("1");
  await row.click();
  await expect(posts(page).last()).toContainText("Which order?");
  // Reading it is no answer.
  await expect(section(page, "Channels")).toContainText("1");
  await page.getByRole("textbox", { name: "Write in #general" }).fill("Newest first.");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(posts(page).last()).toContainText("Newest first.");
  await expect(section(page, "Channels")).toHaveText("Channels");
  expect(asked.ask?.state).toBe("answered");
});

test("what a Foreman asked on a ticket is answered on its page, all at once", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, FOREMAN);
  const { conversation_id } = workspace.file({ place: REPO, title: "Queue", body: "Why." });
  workspace.ask(conversation_id, "Which order?", FOREMAN);
  const second = workspace.ask(conversation_id, "And **how many**?", FOREMAN);
  await page.goto("/#/agents/ag_2");
  const asks = page.getByRole("region", { name: "Foreman asks" });
  await expect(asks).toHaveCount(1);
  await expect(asks).toContainText("Which order?");
  await expect(asks).toContainText("how many");
  await expect(asks.getByRole("link", { name: /#1/ }).first()).toBeVisible();
  await asks.getByRole("textbox", { name: "Answer Foreman" }).fill("Newest first, ten.");
  await asks.getByRole("button", { name: "Send" }).click();
  await expect(asks).toHaveCount(0);
  expect(second.ask?.state).toBe("answered");
});

test("a question in an agent's direct line is answered on its page", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  const line = workspace.addAgent(REPO, FOREMAN);
  const post = workspace.ask(line, "Which first?", FOREMAN);
  await page.goto("/#/agents/ag_2");
  const asks = page.getByRole("region", { name: "Foreman asks" });
  await asks.getByRole("textbox", { name: "Answer Foreman" }).fill("The queue.");
  await asks.getByRole("button", { name: "Send" }).click();
  await expect(asks).toHaveCount(0);
  expect(post.ask?.state).toBe("answered");
});

test("an agent that cannot go on is counted, and one that only rests is not", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, FOREMAN);
  workspace.addAgent(REPO, OPERATOR);
  await page.goto("/#/agents");
  await expect(page.getByRole("link", { name: /kestrel/ })).toBeVisible();
  await expect(section(page, "Agents")).toHaveText("Agents");
  await expect.poll(() => server.feeds.size).toBe(1);
  workspace.setState("ag_1", { state: "failed", line: "The sign-in ran out." });
  await expect(section(page, "Agents")).toContainText("1");
  await page.getByRole("link", { name: /kestrel/ }).click();
  await expect(page.getByRole("region", { name: "About this agent" })).toContainText(
    "The sign-in ran out.",
  );
});

test("a long question is no wider than its screen", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addPlace(REPO, "a-place-with-quite-a-long-name-to-show");
  const line = workspace.addAgent(REPO, FOREMAN);
  workspace.ask(line, `${"long".repeat(80)}\n\n    ${"code ".repeat(60)}`, FOREMAN);
  workspace.setState("ag_2", { state: "blocked", on: "question", line: "wide".repeat(80) });
  await page.goto("/#/agents/ag_2");
  await expect(page.getByRole("region", { name: "Foreman asks" })).toBeVisible();
  const wide = await page.evaluate(() =>
    [...document.querySelectorAll(".page, .page-head, .page-body, .asks, .session-about")]
      .filter((part) => part.scrollWidth > part.clientWidth + 1)
      .map((part) => part.className),
  );
  expect(wide).toEqual([]);
});
