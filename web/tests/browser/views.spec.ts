import { expect, type Page, test } from "./stand";
import { DOCKMASTER, SKIPPER } from "./workspace";

const REPO = "/work/repo";
const heading = (page: Page) => page.getByRole("heading", { level: 1 });
const posts = (page: Page) => page.getByRole("list", { name: "Posts" }).getByRole("listitem");
const at = (path: string, place = REPO) => `/#/${path}?place=${encodeURIComponent(place)}`;
const ticket = (title: string, more = {}) => ({
  place: REPO,
  title,
  body: "Why it matters.",
  ...more,
});

test("from nothing to a filed ticket with a post in it", async ({ page, server }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Add a place" }).click();
  await page.getByLabel(/^Folder/).fill("work/repo");
  await page.getByRole("button", { name: "Add", exact: true }).click();
  await expect(page.getByRole("alert")).toHaveText("a place is a full path");
  await page.getByLabel(/^Folder/).fill(REPO);
  await page.getByRole("button", { name: "Add", exact: true }).click();

  await page.getByRole("link", { name: "File a ticket" }).click();
  await page.getByLabel("Title").fill("Show the queue");
  await page.getByLabel("Text").fill("In **order**.");
  await page.getByLabel("Labels").fill("web, board");
  await page.reload();
  await expect(page.getByLabel("Title")).toHaveValue("Show the queue");
  await page.getByRole("button", { name: "File it" }).click();

  await expect(heading(page)).toHaveText("#1 Show the queue");
  await expect(page).toHaveTitle("#1 Show the queue · Boathouse");
  await page.getByRole("textbox", { name: "Write in #1" }).fill("By rank, please.");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(posts(page).last()).toContainText("By rank, please.");
  await expect(posts(page).last()).toBeInViewport();
  expect(server.workspace.tickets[0]?.labels.map((label) => label.name)).toEqual(["web", "board"]);

  await page.goto(at("file"));
  await expect(page.getByLabel("Title")).toHaveValue("");
});

test("a ticket whose answer got lost is filed once", async ({ page, server }) => {
  server.workspace.addPlace(REPO);
  await page.goto(at("file"));
  await page.getByLabel("Title").fill("Only one");
  await page.getByLabel("Text").fill("Please.");
  server.loseNextAnswer = true;
  await page.getByRole("button", { name: "File it" }).click();
  await expect(page.getByRole("alert")).toContainText("Try again.");
  await page.getByRole("button", { name: "File it" }).click();
  await expect(heading(page)).toHaveText("#1 Only one");
  expect(server.workspace.tickets).toHaveLength(1);
});

test("a ticket goes through its states, and each step shows in its conversation", async ({
  page,
  server,
}) => {
  server.workspace.addPlace(REPO);
  server.workspace.file(ticket("Move me"));
  await page.goto(at("tickets/1"));
  const act = async (name: string, fill?: () => Promise<void>) => {
    await page.getByRole("button", { name, exact: true }).click();
    const dialog = page.getByRole("dialog");
    await fill?.();
    await dialog.getByRole("button", { name, exact: true }).click();
    await expect(dialog).toHaveCount(0);
  };
  await act("Make ready");
  await expect(posts(page).last()).toContainText("You made it ready");
  await act("Claim");
  await act("Finish", async () => {
    await page.getByLabel("What to say").fill("It moves.");
    await page.getByLabel("Pull request").fill("https://example.com/pull/1");
  });
  await expect(posts(page).last()).toContainText("You finished it");
  await expect(posts(page).last()).toContainText("It moves.");
  await act("Close", async () => {
    await page.getByLabel("Reason").selectOption("Merged");
  });
  await expect(page.getByLabel("About this ticket")).toContainText("Merged");
  await expect(page.getByRole("button", { name: "Close", exact: true })).toHaveCount(0);
  expect(server.workspace.tickets[0]).toMatchObject({ state: "closed", closed_as: "merged" });
});

test("a refused action says why and keeps the words", async ({ page, server }) => {
  server.workspace.addPlace(REPO);
  server.workspace.file(ticket("Contested"));
  server.workspace.act(REPO, 1, { action: "promote" });
  await page.goto(at("tickets/1"));
  await page.getByRole("button", { name: "Claim" }).click();
  await page.getByLabel("What to say").fill("Mine now");
  server.workspace.act(REPO, 1, { action: "claim" }, SKIPPER);
  await page.getByRole("dialog").getByRole("button", { name: "Claim" }).click();
  await expect(page.getByRole("alert")).toHaveText("ticket #1 is claimed");
  await expect(page.getByLabel("What to say")).toHaveValue("Mine now");
});

test("an action whose answer got lost is never blindly done again", async ({ page, server }) => {
  server.workspace.addPlace(REPO);
  server.workspace.file(ticket("Doubtful"));
  await page.goto(at("tickets/1"));
  await page.getByRole("button", { name: "Make ready" }).click();
  server.loseNextAnswer = true;
  await page.getByRole("dialog").getByRole("button", { name: "Make ready" }).click();
  await expect(page.getByRole("alert")).toContainText("may have happened or not");
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByLabel("About this ticket")).toContainText("number 1 in the queue");
});

test("an edit sends only what was changed", async ({ page, server }) => {
  server.workspace.addPlace(REPO);
  server.workspace.file(ticket("Before", { labels: ["web"] }));
  await page.goto(at("tickets/1"));
  await page.getByRole("button", { name: "Edit" }).click();
  await page.getByLabel("Title").fill("After");
  const sent = page.waitForRequest((request) => request.method() === "PATCH");
  await page.getByRole("button", { name: "Save" }).click();
  expect((await sent).postDataJSON()).toEqual({ title: "After" });
  await expect(heading(page)).toHaveText("#1 After");
});

test("the board shows what others do, filters, and reorders the queue", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addPlace("/work/other");
  for (const title of ["One", "Two", "Three"]) {
    workspace.file(ticket(title, title === "Two" ? { labels: ["web"] } : {}));
    workspace.act(REPO, workspace.tickets.length, { action: "promote", rank: 9 });
  }
  workspace.file({ ...ticket("Elsewhere"), place: "/work/other" });
  await page.goto("/");
  const column = (name: string) => page.getByRole("region", { name, exact: true });
  const cards = (name: string) => column(name).getByRole("link");
  await expect(cards("Ready")).toHaveText(["#1 One", "#2 Two", "#3 Three"]);
  await expect(cards("New")).toHaveText(["#1 Elsewhere"]);

  await page.getByLabel("Place").selectOption("repo");
  await expect(cards("New")).toHaveCount(0);
  await expect(page.getByRole("button", { name: /^(Up|Down)/ })).toHaveCount(4);
  await page.getByRole("button", { name: "Up: #3" }).click();
  await expect(cards("Ready")).toHaveText(["#1 One", "#3 Three", "#2 Two"]);

  await expect.poll(() => server.feeds.size).toBe(1);
  workspace.act(REPO, 1, { action: "claim" }, SKIPPER);
  await expect(column("Claimed")).toContainText("kestrel");

  await page.getByLabel("Label").selectOption("web");
  await expect(cards("Ready")).toHaveText(["#2 Two"]);
  await page.reload();
  await expect(cards("Ready")).toHaveText(["#2 Two"]);
});

test("posts by others count as unread until they were on the screen", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.file(ticket("Talk"));
  await page.goto("/#/channels");
  const row = page.getByRole("link", { name: /Talk/ });
  await expect(row).toBeVisible();
  await expect.poll(() => server.feeds.size).toBe(1);
  workspace.post(2, "Which order?", SKIPPER);
  workspace.post(2, "See #1.", SKIPPER);
  await expect(row).toContainText("2 unread");
  await expect(page.getByRole("link", { name: /^Channels/ })).toContainText("2 unread");
  await row.click();
  await expect(posts(page).last()).toContainText("See #1.");
  await expect(page.getByText("New", { exact: true }).first()).toBeAttached();
  await posts(page).last().scrollIntoViewIfNeeded();
  await expect(page.getByRole("link", { name: /^Channels/ })).not.toContainText("unread");
  await expect(page.getByRole("link", { name: "#1", exact: true })).toHaveAttribute(
    "href",
    at("tickets/1").slice(1),
  );
});

test("a long channel opens at its end and goes back page by page", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  for (let n = 1; n <= 120; n += 1) workspace.post(1, `post ${n}`);
  await page.goto("/#/channels/1");
  await expect(page.getByText("post 120", { exact: true })).toBeInViewport();
  await expect(posts(page)).toHaveCount(50);
  const older = page.getByRole("button", { name: "Show older posts" });
  await older.click();
  await expect(posts(page)).toHaveCount(100);
  await older.click();
  await expect(posts(page)).toHaveCount(120);
  await expect(older).toHaveCount(0);
  workspace.post(1, "and one more", SKIPPER);
  await expect(posts(page)).toHaveCount(121);
});

test("a ticket shows how far a post got with the agent that holds it", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, SKIPPER);
  const line = workspace.file(ticket("Talk")).conversation_id;
  workspace.act(REPO, 1, { action: "promote" });
  workspace.act(REPO, 1, { action: "claim" }, SKIPPER);
  await page.goto("/#/channels");
  await page.getByRole("link", { name: /Talk/ }).click();
  await page.getByRole("textbox", { name: "Write in #1" }).fill("How far are you?");
  await page.getByRole("button", { name: "Send" }).click();
  const seen = page.getByRole("list", { name: "Who has seen it" });
  await expect(seen).toHaveText("kestrel has not seen it yet");
  await expect.poll(() => server.feeds.size).toBe(1);
  const post = workspace.conversations.find((one) => one.id === line)?.posts.at(-1)?.id ?? 0;
  workspace.take(line, post, SKIPPER);
  await expect(seen).toContainText("kestrel has seen it");
  workspace.take(line, post, SKIPPER, "Half way.");
  await expect(seen).toContainText("kestrel answered");
  await expect(page.getByText("Half way.")).toBeVisible();
});

test("a post in a channel stays open until the Dockmaster has answered it", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  await page.goto("/#/channels/1");
  await expect.poll(() => server.feeds.size).toBe(1);
  const write = async (text: string) => {
    await page.getByRole("textbox", { name: "Write in #general" }).fill(text);
    await page.getByRole("button", { name: "Send" }).click();
    await expect(page.getByText(text)).toBeVisible();
  };
  await write("Is anybody there?");
  const seen = page.locator(".receipts");
  await expect(seen).toContainText("Open");
  await expect(seen).toContainText("Waits for a Dockmaster");

  workspace.addAgent(REPO, DOCKMASTER);
  await write("What is left?");
  await expect(seen.last()).toContainText("Open");
  await expect(seen.last()).toContainText("Dockmaster has not seen it yet");
  const post = workspace.conversations[0]?.posts.at(-1)?.id ?? 0;
  workspace.take(1, post, DOCKMASTER);
  await expect(seen.last()).toContainText("Dockmaster has seen it");
  await expect(seen.last()).toContainText("Open");
  workspace.take(1, post, DOCKMASTER, "One ticket.");
  await expect(seen.last()).toContainText("Dockmaster answered");
  await expect(seen.last()).not.toContainText("Open");
  // The first one was written before there was a Dock, and nobody has taken it yet.
  await page.goto("/#/channels");
  await expect(page.getByRole("link", { name: /general/ })).toContainText("1 open");
});

test("a post tells the agents that were chosen, also after a reload", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, SKIPPER);
  workspace.addAgent(REPO, DOCKMASTER);
  workspace.file(ticket("Talk"));
  const agents = page.getByRole("group", { name: "Agents to tell" }).getByRole("checkbox");

  // The Dockmaster gets every post in a channel, so there is nobody to choose.
  await page.goto("/#/channels/1");
  await expect(page.getByRole("textbox", { name: "Write in #general" })).toBeVisible();
  await expect(page.getByText("Tell an agent")).toHaveCount(0);

  await page.goto(at("tickets/1"));
  await page.getByText("Tell an agent").click();
  await expect(agents).toHaveCount(2);
  await page.getByRole("checkbox", { name: "kestrel" }).check();
  await page.getByRole("textbox", { name: "Write in #1" }).fill("Please look.");
  await page.reload();
  await expect(page.getByText("Telling kestrel")).toBeVisible();
  server.loseNextAnswer = true;
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.getByRole("alert").first()).toBeVisible();

  // With somebody else to tell it is another post, so the server must not answer with the first one.
  await page.getByText("Telling kestrel").click();
  await page.getByRole("checkbox", { name: "Dockmaster" }).check();
  await page.getByRole("button", { name: "Send" }).click();
  const seen = page.getByRole("list", { name: "Who has seen it" }).last();
  await expect(seen).toContainText("Dockmaster has not seen it yet");
  await expect(seen).toContainText("kestrel has not seen it yet");
  await expect(page.getByText("Tell an agent")).toBeVisible();
});

test("a channel is opened, archived and opened again", async ({ page, server }) => {
  server.workspace.addPlace(REPO);
  await page.goto("/#/channels");
  await page.getByRole("button", { name: "Open a channel in repo" }).click();
  await page.getByLabel("Name").fill("release");
  await page.getByRole("button", { name: "Open", exact: true }).click();
  await expect(heading(page).last()).toHaveText("#release");
  await page.getByRole("button", { name: "Archive" }).click();
  await expect(page.getByText("takes no posts")).toBeVisible();
  await expect(page.getByRole("textbox")).toHaveCount(0);
  await page.getByRole("button", { name: "Open it again" }).click();
  await expect(page.getByRole("textbox", { name: "Write in #release" })).toBeVisible();
  await page.goto("/#/channels/1");
  await expect(page.getByRole("textbox", { name: "Write in #general" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Archive" })).toHaveCount(0);
});

test("a place is a category: general, other channels, then tickets", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addPlace("/work/other");
  const line = workspace.addAgent(REPO, SKIPPER);
  workspace.file(ticket("Talk"));
  await page.goto("/#/channels");
  await page.getByRole("button", { name: "Open a channel in repo" }).click();
  await page.getByLabel("Name").fill("alpha");
  await page.getByRole("button", { name: "Open", exact: true }).click();
  await expect(heading(page).last()).toHaveText("#alpha");
  await page.goto("/#/channels");
  const rows = page.getByRole("region", { name: "repo", exact: true }).getByRole("link");
  await expect(rows).toHaveText(["#general", "#alpha", "#1Talk"]);

  // Folded, it shows only what is new, and stays that way.
  const category = page.getByRole("button", { name: "repo", exact: true });
  await category.click();
  await expect(rows).toHaveCount(0);
  await expect.poll(() => server.feeds.size).toBe(1);
  workspace.post(1, "Look here.", DOCKMASTER);
  await expect(rows).toHaveText([/^#general/]);
  await page.reload();
  await expect(category).toHaveAttribute("aria-expanded", "false");
  await expect(rows).toHaveCount(1);
  await expect(
    page.getByRole("region", { name: "other", exact: true }).getByRole("link"),
  ).toHaveCount(1);
  await category.click();
  await expect(rows).toHaveCount(3);

  // What Boathouse tells an agent in its direct line is nothing to read, and its session shows it.
  workspace.post(line, "Your plan goes on.", { kind: "program" });
  await expect(page.getByRole("link", { name: /^Channels/ })).toContainText("1 unread");
  await expect(rows).toHaveCount(3);
  await page.goto(`/#/channels/${line}`);
  await expect(heading(page).last()).toHaveText("kestrel");
  await expect(page.getByRole("textbox")).toHaveCount(0);
});

test("a post written while the server is down is there once it is back", async ({
  page,
  server,
}) => {
  server.workspace.addPlace(REPO);
  server.workspace.file(ticket("Survive"));
  await page.goto(at("tickets/1"));
  const text = page.getByRole("textbox", { name: "Write in #1" });
  await text.fill("Still here?");
  await server.stop();
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.getByRole("alert").first()).toContainText("did not answer");
  await expect(text).toHaveValue("Still here?");
  await server.start();
  await expect(page.getByText("Connection lost")).toHaveCount(0);
  await page.getByRole("button", { name: "Send" }).click();
  await expect(posts(page).last()).toContainText("Still here?");
  expect(server.workspace.conversations[1]?.posts).toHaveLength(2);
});

test("a ticket that is not there says so", async ({ page, server }) => {
  server.workspace.addPlace(REPO);
  await page.goto(at("tickets/9"));
  await expect(page.getByRole("alert")).toContainText("there is no ticket #9");
});

test("no view is wider than its screen, and no button too narrow for its words", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addPlace(REPO, "a-place-with-quite-a-long-name-to-show");
  workspace.file(ticket(`A${"very".repeat(20)}long title`, { labels: ["one", "two", "three"] }));
  for (const path of ["/#/board", "/#/channels", "/#/channels/2", at("tickets/1"), at("file")]) {
    await page.goto(path);
    await expect(page.getByRole("heading").first()).toBeAttached();
    await expect(page.getByText("Loading…")).toHaveCount(0);
    const wide = await page.evaluate(() =>
      [...document.querySelectorAll(".page, .split-list, .view, .button")]
        .filter((part) => part.scrollWidth > part.clientWidth + 1)
        .map((part) => part.className),
    );
    expect(wide, path).toEqual([]);
  }
});

test("the board shows what one agent has, and keeps the order of the whole queue", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, SKIPPER);
  for (const title of ["Held", "Assigned", "Behind it", "Nobody's"]) {
    workspace.file({ place: REPO, title, body: "Why." });
  }
  for (const [number, rank] of [
    [1, 1],
    [2, 1],
    [3, 2],
  ] as const) {
    workspace.act(REPO, number, { action: "promote", rank });
    if (number === 1) workspace.act(REPO, 1, { action: "claim" }, SKIPPER);
  }
  await page.goto("/#/board");
  const cards = page.locator(".card > a");
  await expect(cards).toHaveCount(4);
  await page.evaluate(() =>
    fetch("/api/v1/tickets/2/assign?place=%2Fwork%2Frepo", {
      method: "POST",
      body: JSON.stringify({ boat_id: "bt_1", seen_holder: null, text: "" }),
    }),
  );
  await page.getByRole("combobox", { name: "Agent" }).selectOption("kestrel");
  await expect(cards).toHaveText(["#2 Assigned", "#1 Held"]);
  // Another ticket stands behind this one, although it is not shown.
  await expect(page.getByRole("button", { name: "Down: #2" })).toBeVisible();
  await page.reload();
  await expect(cards).toHaveCount(2);
  await page.getByRole("combobox", { name: "Agent" }).selectOption("Every agent");
  await expect(cards).toHaveCount(4);
});

test("a label does not look like a state", async ({ page, server }) => {
  // The stand-in gives every label the colour that Ready has.
  server.workspace.addPlace(REPO);
  server.workspace.file(ticket("Labelled", { labels: ["web"] }));
  Object.assign(server.workspace.tickets[0] ?? {}, { state: "ready", rank: 1 });
  await page.goto(at("tickets/1"));
  const fill = (text: string) =>
    page
      .getByRole("main")
      .getByText(text, { exact: true })
      .first()
      .evaluate((chip) => getComputedStyle(chip).backgroundColor);
  expect(await fill("Ready")).not.toBe(await fill("web"));
});
