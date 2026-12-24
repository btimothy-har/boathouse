import { type Boathouse, expect, type Page, test } from "./boathouse";

const REPO = "/work/repo";
const heading = (page: Page) => page.getByRole("heading", { level: 1 }).last();
const posts = (page: Page) => page.getByRole("list", { name: "Posts" }).getByRole("listitem");
const composer = (page: Page) => page.getByRole("textbox", { name: /^Write in/ });
const send = (page: Page) => page.getByRole("button", { name: "Send" });
const ticketAt = (number: number) => `/#/tickets/${number}?place=${encodeURIComponent(REPO)}`;

async function signIn(page: Page, boathouse: Boathouse) {
  await page.goto(await boathouse.run("link"));
  await expect(heading(page)).toHaveText("Board");
}

async function addPlace(page: Page) {
  await page.getByRole("button", { name: "Add a place" }).click();
  await page.getByLabel(/^Folder/).fill(REPO);
  await page.getByRole("button", { name: "Add", exact: true }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
}

async function file(page: Page, title: string, labels = "") {
  await page.goto("/#/file");
  await page.getByLabel("Title").fill(title);
  await page.getByLabel(/^Text/).fill("Because **it matters**.");
  await page.getByLabel(/^Labels/).fill(labels);
  await page.getByRole("button", { name: "File it" }).click();
  await expect(heading(page)).toContainText(title);
}

async function act(page: Page, name: string, words = "") {
  // A browser draws a tab behind another one about once a second, and each click waits for it to be drawn.
  await page.bringToFront();
  await page.getByRole("button", { name, exact: true }).click();
  const dialog = page.getByRole("dialog");
  if (words) await dialog.getByLabel(/^What to say/).fill(words);
  await dialog.getByRole("button", { name, exact: true }).click();
  await expect(dialog).toHaveCount(0);
}

test("a ticket and its posts outlive a server that is killed in the middle of a write", async ({
  page,
  boathouse,
}) => {
  await signIn(page, boathouse);
  await addPlace(page);
  await file(page, "Survive");

  const texts = [0, 1, 3, 8, 20].map((wait) => ({ wait, text: `killed after ${wait} ms` }));
  for (const { wait, text } of texts) {
    await composer(page).fill(text);
    await send(page).click();
    await page.waitForTimeout(wait);
    await boathouse.stop("SIGKILL");
    await boathouse.start();
    await expect(page.getByText("Connection lost")).toHaveCount(0, { timeout: 15_000 });
    // Once the sending has ended, the post is stored or the draft is still here to be sent again. Never neither.
    await expect(composer(page)).toBeEditable();
    if ((await composer(page).inputValue()) !== "") await send(page).click();
    await expect(composer(page)).toHaveValue("");
    await expect(posts(page).filter({ hasText: text })).toHaveCount(1);
  }

  await page.reload();
  await expect(heading(page)).toHaveText("#1 Survive");
  await expect(posts(page)).toHaveCount(1 + texts.length);
  for (const { text } of texts) {
    await expect(posts(page).filter({ hasText: text })).toHaveCount(1);
  }
});

test("yesterday's backup brings back yesterday", async ({ page, boathouse }) => {
  await signIn(page, boathouse);
  await addPlace(page);
  await file(page, "From yesterday");
  // The start above backed up an empty store. The next one, on another day, backs up this ticket.
  await boathouse.stop();
  await boathouse.letADayPass();
  await boathouse.start();
  await boathouse.stop();
  await boathouse.letADayPass();
  await boathouse.start();
  await expect(page.getByText("Connection lost")).toHaveCount(0, { timeout: 15_000 });
  await file(page, "From today");

  await boathouse.stop();
  const [yesterday = ""] = (await boathouse.run("restore")).split("\n").slice(-2);
  await boathouse.run("restore", yesterday);
  await boathouse.start();
  await expect(heading(page)).toHaveText("Sign in to Boathouse", { timeout: 15_000 });
  await signIn(page, boathouse);
  await expect(page.getByRole("link", { name: "From yesterday" })).toBeVisible();
  await expect(page.getByRole("link", { name: "From today" })).toHaveCount(0);
});

test("a ticket's whole life, seen in two tabs", async ({ page, context, boathouse }) => {
  await signIn(page, boathouse);
  await addPlace(page);
  await file(page, "First", "web, board");
  await file(page, "Second");
  const board = await context.newPage();
  await board.goto(`/#/board?place=${encodeURIComponent(REPO)}`);
  const cards = (state: string) =>
    board.getByRole("region", { name: state, exact: true }).getByRole("link");
  await expect(cards("New")).toHaveText(["#1 First", "#2 Second"]);

  await act(page, "Make ready");
  await expect(cards("Ready")).toHaveText(["#2 Second"]);
  await board.bringToFront();
  await board.getByRole("button", { name: "Make ready: #1" }).click();
  await expect(cards("Ready")).toHaveText(["#1 First", "#2 Second"]);
  await board.getByRole("button", { name: "Down: #1" }).click();
  await expect(cards("Ready")).toHaveText(["#2 Second", "#1 First"]);

  await act(page, "Claim");
  await expect(cards("Claimed")).toHaveText(["#2 Second"]);
  await act(page, "Report blocked", "Waiting for #1.");
  await expect(cards("Blocked")).toHaveText(["#2 Second"]);
  await act(page, "Pick up again");
  await act(page, "Release", "Not now.");
  await act(page, "Claim");
  await act(page, "Finish", "It works.");
  await expect(cards("Done")).toHaveText(["#2 Second"]);
  await act(page, "Send back");
  await act(page, "Close");
  await expect(cards("Ready")).toHaveText(["#1 First"]);
  await expect(posts(page).last()).toContainText("You closed it");
  await board.bringToFront();
  await board.getByLabel("Closed").check();
  await expect(cards("Closed")).toHaveText(["#2 Second"]);

  await board.getByLabel("Label").selectOption("web");
  await expect(cards("Closed")).toHaveCount(0);
  await expect(cards("Ready")).toHaveText(["#1 First"]);

  await page.bringToFront();
  await page.goto(ticketAt(1));
  await page.getByRole("button", { name: "Edit" }).click();
  await page.getByLabel("Title").fill("First, renamed");
  await page.getByLabel(/^Waits for/).fill("2");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(heading(page)).toHaveText("#1 First, renamed");
  await expect(cards("Ready")).toHaveText(["#1 First, renamed"]);
});

test("channels are opened, written in and archived, and refusals are shown", async ({
  page,
  boathouse,
}) => {
  await signIn(page, boathouse);
  await addPlace(page);
  await page.goto("/#/channels");
  await page.getByRole("button", { name: "Open a channel in repo" }).click();
  await page.getByLabel("Name").fill("not a name!");
  await page.getByRole("button", { name: "Open", exact: true }).click();
  await expect(page.getByRole("dialog").getByRole("alert")).not.toBeEmpty();
  await page.getByLabel("Name").fill("release");
  await page.getByRole("button", { name: "Open", exact: true }).click();
  await expect(heading(page)).toHaveText("#release");
  await composer(page).fill("| a | b |\n| --- | ---: |\n| 1 | 2 |");
  await send(page).click();
  await expect(page.getByRole("cell", { name: "2" })).toHaveCSS("text-align", "right");
  await page.getByRole("button", { name: "Archive" }).click();
  await expect(page.getByText("takes no posts")).toBeVisible();
  await page.getByRole("button", { name: "Open it again" }).click();
  await expect(composer(page)).toBeVisible();
});

test("signing out ends the sign-in in every tab, and a link works once", async ({
  page,
  context,
  boathouse,
}) => {
  const link = await boathouse.run("link");
  await page.goto(link);
  await expect(heading(page)).toHaveText("Board");
  const other = await context.newPage();
  await other.goto("/");
  await expect(heading(other)).toHaveText("Board");
  await page.goto("/#/channels");
  await page.getByRole("button", { name: "Sign out" }).click();
  for (const tab of [page, other]) {
    await expect(heading(tab)).toHaveText("Sign in to Boathouse");
  }
  await page.goto(link);
  await expect(page.getByRole("alert")).toContainText("used already or is too old");
});
