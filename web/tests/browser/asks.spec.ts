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
  workspace.addAgent(REPO, FOREMAN);
  workspace.ask(1, `${"long".repeat(80)}\n\n    ${"code ".repeat(60)}`, FOREMAN);
  workspace.setState("ag_2", { state: "blocked", on: "question", line: "wide".repeat(80) });
  for (const [path, text] of [
    ["channels/1", /^long/],
    ["agents/ag_2", /wide/],
  ] as const) {
    await page.goto(`/#/${path}`);
    await expect(page.getByText(text).first()).toBeVisible();
    const wide = await page.evaluate(() =>
      [...document.querySelectorAll(".page, .page-head, .page-body, .posts, .session-about")]
        .filter((part) => part.scrollWidth > part.clientWidth + 1)
        .map((part) => part.className),
    );
    expect(wide, path).toEqual([]);
  }
});
