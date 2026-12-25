import { type Boathouse, CORE, expect, type Page, tell, test } from "./boathouse";

const heading = (page: Page) => page.getByRole("heading", { level: 1 }).last();
const about = (page: Page) => page.getByRole("region", { name: "About this agent" });
const session = (page: Page) => page.getByRole("list", { name: "Session", exact: true });
const dialog = (page: Page) => page.getByRole("dialog");

/** Signs in, adds a repository, and opens a Dock and a Boat in it. The Boat's page is open then. */
async function openBoth(page: Page, boathouse: Boathouse) {
  const repository = await boathouse.repository();
  await page.goto(await boathouse.run("link"));
  await page.getByRole("button", { name: "Add a place" }).click();
  await page.getByLabel(/^Folder/).fill(repository);
  await page.getByRole("button", { name: "Add", exact: true }).click();
  await expect(dialog(page)).toHaveCount(0);
  await page.goto("/#/agents");
  await page.getByRole("button", { name: "Open a dock" }).click();
  await dialog(page).getByRole("button", { name: "Open" }).click();
  await expect(heading(page)).toHaveText("Dockmaster");
  await page.goto("/#/agents");
  await page.getByRole("button", { name: "Open a boat" }).click();
  await page.getByLabel("Name").fill("kestrel");
  await dialog(page).getByRole("button", { name: "Open" }).click();
  await expect(heading(page)).toHaveText("kestrel");
}

const play = (script: { steps?: unknown[]; say?: string }) => `PLAY ${JSON.stringify(script)}`;

test.describe("on a machine without terminals", () => {
  test.use({ agents: "without a core" });

  test("agents say why they do not run, and what is asked of them is refused in words", async ({
    page,
    boathouse,
  }) => {
    await openBoth(page, boathouse);
    await expect(about(page)).toContainText("does not run and did not start", {
      timeout: 20_000,
    });
    await expect(about(page)).toContainText("Not running");
    await about(page).getByText("Tickets and working copy").click();
    await expect(about(page)).toContainText(/Branch\s*boat\/\d/);
    await about(page).getByRole("button", { name: "Restart" }).click();
    await dialog(page).getByRole("button", { name: "Restart" }).click();
    await expect(about(page)).toContainText("Starting");
    await expect(about(page)).toContainText("does not run and did not start", { timeout: 20_000 });
    await page.getByRole("button", { name: "Terminal" }).click();
    await expect(page.getByRole("alert")).toContainText("has no terminal yet");
    await page.goto("/#/waiting");
    for (const name of ["Dockmaster", "kestrel"]) {
      const card = page.getByRole("region", { name: `${name} waits` });
      await expect(card).toContainText("does not run and did not start");
    }
  });
});

test.describe("in a real core", () => {
  test.use({ agents: "in a core" });
  test.skip(!CORE, "BOATHOUSE_TEST_CORE does not name a program that keeps terminals");

  test("a question from an agent is answered under Waiting on you, and it hears the answer", async ({
    page,
    boathouse,
  }) => {
    await openBoth(page, boathouse);
    await page.goto("/#/agents");
    await page.getByRole("link", { name: /^Dockmaster/ }).click();
    await expect(about(page)).toContainText("Idle", { timeout: 30_000 });
    // Without a ticket it asks in its direct line.
    const ask = { tool: "ask_person", arguments: { text: "Which order?" } };
    await tell(page, "Dockmaster", play({ steps: [{ call: ask }] }));
    await page.getByRole("link", { name: /^Waiting.*1/ }).click();
    const card = page.getByRole("region", { name: "Asked in Dockmaster" });
    await expect(card).toContainText("Which order?");
    const answer = `PLAY ${JSON.stringify({ say: "Newest first it is." })}`;
    await card.getByRole("textbox", { name: "Answer Dockmaster" }).fill(answer);
    await card.getByRole("button", { name: "Send" }).click();
    await expect(page.getByText("Nothing waits for you")).toBeVisible();
    await page.goto("/#/agents");
    await page.getByRole("link", { name: /^Dockmaster/ }).click();
    await expect(session(page).getByText("Newest first it is.", { exact: true })).toBeVisible();
  });

  test("a post in a channel waits for a Dock, and stays open until its Dockmaster answers", async ({
    page,
    boathouse,
  }) => {
    const repository = await boathouse.repository();
    await page.goto(await boathouse.run("link"));
    await page.getByRole("button", { name: "Add a place" }).click();
    await page.getByLabel(/^Folder/).fill(repository);
    await page.getByRole("button", { name: "Add", exact: true }).click();
    await expect(dialog(page)).toHaveCount(0);
    await page.goto("/#/channels");
    await page.getByRole("link", { name: /general/ }).click();
    await page.getByRole("textbox", { name: "Write in #general" }).fill("What is left?");
    await page.getByRole("button", { name: "Send" }).click();
    const posts = page.getByRole("list", { name: "Posts" });
    await expect(posts).toContainText("OpenWaits for a Dockmaster");

    await page.getByRole("button", { name: "Open a dock" }).click();
    await dialog(page).getByRole("button", { name: "Open" }).click();
    await expect(posts).toContainText("Dockmaster has not seen it yet", { timeout: 30_000 });
    const answer = { tool: "post", arguments: { channel: "general", text: "Nothing." } };
    await tell(
      page,
      "Dockmaster",
      play({ steps: [{ call: { tool: "read_posts", arguments: {} } }, { call: answer }] }),
    );
    await expect(posts).toContainText("Dockmaster answered", { timeout: 30_000 });
    await expect(posts).toContainText("Nothing.");
    await expect(posts.getByText("Open", { exact: true })).toHaveCount(0);
    await page.goto("/#/channels");
    await expect(page.getByRole("link", { name: /general/ })).not.toContainText("open");
  });

  test("a boat takes a post, is stopped, outlives a killed server, restarts and closes", async ({
    page,
    boathouse,
  }) => {
    await openBoth(page, boathouse);
    await expect(about(page)).toContainText("Idle", { timeout: 30_000 });
    await tell(page, "kestrel", play({ say: "All quiet here." }));
    await expect(session(page)).toContainText("All quiet here.");

    await tell(page, "kestrel", play({ steps: [{ wait: 60_000 }], say: "Never said." }));
    await expect(about(page).getByText("Working", { exact: true })).toBeVisible();
    await about(page).getByRole("button", { name: "Stop" }).click();
    await expect(about(page)).toContainText("Turn ended");

    await boathouse.stop("SIGKILL");
    await boathouse.start();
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
    await expect(about(page)).toContainText("Idle", { timeout: 30_000 });
    await expect(session(page)).toContainText("Still here.");
    await tell(page, "kestrel", play({ say: "Back again." }));
    await expect(session(page)).toContainText("Back again.");

    await about(page).getByRole("button", { name: "Close" }).click();
    await dialog(page).getByRole("button", { name: "Close" }).click();
    await expect(dialog(page)).toHaveCount(0, { timeout: 30_000 });
    await expect(about(page)).toContainText("Closed");
  });
});
