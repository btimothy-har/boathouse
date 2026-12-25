import type { AgentsResponse } from "../../src/wire";
import {
  addWorksite,
  ask,
  CORE,
  expect,
  type Hopper,
  type Page,
  tell,
  test,
  write,
} from "./hopper";

const heading = (page: Page) => page.getByRole("heading", { level: 1 }).last();
const about = (page: Page) => page.getByRole("region", { name: "About this agent" });
const session = (page: Page) => page.getByRole("list", { name: "Session", exact: true });
const dialog = (page: Page) => page.getByRole("dialog");

/** Signs in, adds a repository, and has a Foreman and a Job in it. The Job's page is open then. */
async function openBoth(page: Page, hopper: Hopper) {
  const repository = await hopper.repository();
  await addWorksite(page, hopper, repository);
  await write(page, "Is anybody there?");
  await expect.poll(async () => (await ask<AgentsResponse>(page, "agents")).agents.length).toBe(1);
  // A Job is the Foreman's to open, so the app has no button for one.
  await ask(page, "jobs", { place: repository, name: "kestrel" });
  await page.goto("/#/agents");
  await page.getByRole("link", { name: /^kestrel/ }).click();
  await expect(heading(page)).toHaveText("kestrel");
}

const play = (script: { steps?: unknown[]; say?: string }) => `PLAY ${JSON.stringify(script)}`;

test.describe("on a machine without terminals", () => {
  test.use({ agents: "without a core" });

  test("agents say why they do not run, and what is asked of them is refused in words", async ({
    page,
    hopper,
  }) => {
    await openBoth(page, hopper);
    await expect(about(page)).toContainText("does not run and did not start", {
      timeout: 20_000,
    });
    await expect(about(page)).toContainText("Not running");
    await about(page).getByText("Tickets and working copy").click();
    await expect(about(page)).toContainText(/Branch\s*job\/\d/);
    await about(page).getByRole("button", { name: "Restart" }).click();
    await dialog(page).getByRole("button", { name: "Restart" }).click();
    await expect(about(page)).toContainText("Starting");
    await expect(about(page)).toContainText("does not run and did not start", { timeout: 20_000 });
    await page.getByRole("button", { name: "Terminal" }).click();
    await expect(page.getByRole("alert")).toContainText("has no terminal yet");
  });
});

test.describe("in a real core", () => {
  test.use({ agents: "in a core" });
  test.skip(!CORE, "HOPPER_TEST_CORE does not name a program that keeps terminals");

  test("a question from the Foreman marks its channel, and it hears the answer", async ({
    page,
    hopper,
  }) => {
    await openBoth(page, hopper);
    await page.goto("/#/agents");
    await page.getByRole("link", { name: /^Foreman/ }).click();
    await expect(about(page)).toContainText(/Idle|Done/, { timeout: 30_000 });
    // It asks in a channel, which is #general unless it names another.
    const question = { tool: "ask_person", arguments: { text: "Which order?" } };
    await tell(page, "Foreman", play({ steps: [{ call: question }] }));
    await page.goto("/#/channels");
    const general = page.getByRole("link", { name: /general/ });
    await expect(general).toContainText("needs you", { timeout: 30_000 });
    await write(page, "Newest first.");
    await page.goto("/#/channels");
    await expect(general).not.toContainText("needs you");
    await tell(page, "Foreman", play({ steps: [{ call: { tool: "read_posts", arguments: {} } }] }));
    await page.goto("/#/agents");
    await page.getByRole("link", { name: /^Foreman/ }).click();
    await expect(session(page)).toContainText("Newest first.", { timeout: 30_000 });
  });

  test("a message brings a Foreman online, which then reads it, also when it was closed since", async ({
    page,
    hopper,
  }) => {
    await addWorksite(page, hopper, await hopper.repository());
    await page.goto("/#/channels");
    const site = page.getByRole("region", { name: "repo", exact: true });
    await expect(site).toContainText("Foreman · Offline");

    const posts = page.getByRole("list", { name: "Posts" });
    const answers = async (question: string, text: string) => {
      const read = { tool: "read_posts", arguments: {} };
      const post = { tool: "post", arguments: { channel: "general", text } };
      // It is told that something waits before anybody else says a word to it.
      await page.goto("/#/agents");
      await page.getByRole("link", { name: /^Foreman/ }).click();
      await expect(session(page)).toContainText("1 from the person", { timeout: 30_000 });
      await tell(page, "Foreman", play({ steps: [{ call: read }, { call: post }] }));
      await page.goto("/#/channels");
      await page.getByRole("link", { name: /general/ }).click();
      await expect(posts).toContainText(text, { timeout: 30_000 });
      const asked = posts.getByRole("listitem").filter({ hasText: question });
      await expect(asked.getByRole("img", { name: /^Seen by Foreman/ })).toBeVisible();
    };

    await write(page, "What is left?");
    await answers("What is left?", "Nothing.");

    await page.goto("/#/agents");
    await page.getByRole("link", { name: /^Foreman/ }).click();
    await about(page).getByRole("button", { name: "Close" }).click();
    await dialog(page).getByRole("button", { name: "Close" }).click();
    await expect(dialog(page)).toHaveCount(0, { timeout: 30_000 });
    await page.goto("/#/channels");
    await expect(site).toContainText("Foreman · Offline");
    await write(page, "And now?");
    await answers("And now?", "Still nothing.");
  });

  test("a job takes a post, is stopped, outlives a killed server, restarts and closes", async ({
    page,
    hopper,
  }) => {
    await openBoth(page, hopper);
    await expect(about(page)).toContainText(/Idle|Done/, { timeout: 30_000 });
    await tell(page, "kestrel", play({ say: "All quiet here." }));
    await expect(session(page)).toContainText("All quiet here.");

    await tell(page, "kestrel", play({ steps: [{ wait: 60_000 }], say: "Never said." }));
    await expect(about(page).getByText("Working", { exact: true })).toBeVisible();
    await about(page).getByRole("button", { name: "Stop" }).click();
    await expect(about(page)).toContainText("Done");

    await hopper.stop("SIGKILL");
    await hopper.start();
    await expect(page.getByText("Connection lost")).toHaveCount(0, { timeout: 15_000 });
    await tell(page, "kestrel", play({ say: "Still here." }));
    await expect(session(page)).toContainText("Still here.");
    await page.getByRole("button", { name: "Terminal" }).click();
    await expect(page.getByRole("region", { name: "Terminal screen" })).not.toBeEmpty();
    await page.getByRole("button", { name: "Press Up" }).click();
    await expect(page.getByRole("alert")).toHaveCount(0);
    await page.getByRole("button", { name: "Session" }).click();

    await about(page).getByRole("button", { name: "Restart" }).click();
    await dialog(page).getByRole("button", { name: "Restart" }).click();
    await expect(dialog(page)).toHaveCount(0);
    await expect(about(page)).toContainText(/Idle|Done/, { timeout: 30_000 });
    await expect(session(page)).toContainText("Still here.");
    await tell(page, "kestrel", play({ say: "Back again." }));
    await expect(session(page)).toContainText("Back again.");

    await about(page).getByRole("button", { name: "Close" }).click();
    await dialog(page).getByRole("button", { name: "Close" }).click();
    await expect(dialog(page)).toHaveCount(0, { timeout: 30_000 });
    await expect(about(page)).toContainText("Closed");
  });
});
