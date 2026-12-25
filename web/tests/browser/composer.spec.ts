import { expect, type Page, test } from "./stand";
import { OPERATOR } from "./workspace";

// Channel 1 is `general` in the first worksite, and channel 2 in the second.
test.beforeEach(({ server }) => {
  server.workspace.addWorksite("/work/repo");
  server.workspace.addWorksite("/work/other");
});

const open = (page: Page, conversation = 1) => page.goto(`/#/channels/${conversation}`);
const composer = (page: Page) => page.getByRole("textbox", { name: "Write in #general" });
const send = (page: Page) => page.getByRole("button", { name: "Send" }).click();
const posts = (page: Page) => page.getByRole("list", { name: "Posts" }).getByRole("listitem");

test("a draft survives a reload and stays in its own conversation", async ({ page }) => {
  await open(page);
  await composer(page).fill("half a thought");
  await page.reload();
  await expect(composer(page)).toHaveValue("half a thought");

  await open(page, 2);
  await expect(composer(page)).toHaveValue("");
  await composer(page).fill("another one");
  await open(page, 1);
  await expect(composer(page)).toHaveValue("half a thought");
});

test("a sent post leaves no draft behind", async ({ page }) => {
  await open(page);
  await composer(page).fill("done");
  await send(page);
  await expect(posts(page)).toHaveCount(1);
  await expect(composer(page)).toHaveValue("");
  await page.reload();
  await expect(posts(page)).toHaveCount(1);
  await expect(composer(page)).toHaveValue("");
});

test("a refused post keeps its text and shows the reason", async ({ page }) => {
  await open(page);
  await composer(page).fill("x".repeat(8001));
  await send(page);
  await expect(page.getByRole("alert")).toHaveText("a post needs a text of 1 to 8000 characters");
  await expect(composer(page)).toHaveValue("x".repeat(8001));
});

test("a post whose answer got lost is stored once, even when sent again after a reload", async ({
  page,
  server,
}) => {
  await open(page);
  await composer(page).fill("only once");
  server.loseNextAnswer = true;
  await send(page);
  await expect(page.getByRole("alert")).toContainText("Try again.");
  await page.reload();
  await send(page);
  await expect(composer(page)).toHaveValue("");
  await expect(posts(page)).toHaveCount(1);

  // The same words written anew are another post.
  await composer(page).fill("only once");
  await send(page);
  await expect(posts(page)).toHaveCount(2);
});

test("a draft follows what is typed in another tab", async ({ page, context }) => {
  await open(page);
  const other = await context.newPage();
  await open(other);
  await expect(composer(other)).toBeVisible();
  await composer(page).fill("from the first");
  await expect(composer(other)).toHaveValue("from the first");
});

test("Enter sends with a keyboard and starts a new line on a phone", async ({ page }, info) => {
  await open(page);
  await composer(page).fill("one");
  await composer(page).press("Enter");
  if (info.project.name === "phone") {
    await expect(composer(page)).toHaveValue("one\n");
    await expect(posts(page)).toHaveCount(0);
  } else {
    await expect(posts(page)).toHaveCount(1);
    await composer(page).fill("two");
    await composer(page).press("Shift+Enter");
    await expect(composer(page)).toHaveValue("two\n");
  }
});

test("a phone shows the list or what is open in it, and a wide screen shows both", async ({
  page,
}, info) => {
  const list = page.getByRole("region", { name: "Conversations" });
  await open(page);
  await expect(composer(page)).toBeInViewport();
  if (info.project.name === "phone") {
    await expect(list).toBeHidden();
    await page.getByRole("link", { name: "Back" }).click();
    await expect(list).toBeVisible();
    await expect(composer(page)).toBeHidden();
  } else {
    await expect(list).toBeVisible();
  }
});

test("what an agent writes stays text, and long parts scroll by themselves", async ({
  page,
  server,
}) => {
  server.workspace.post(
    1,
    [
      '<b onclick="window.hacked = true">not markup</b>',
      "",
      `| ${"a long heading ".repeat(8)} | Time |\n| --- | ---: |\n| passed | 12 |`,
      "",
      `\`\`\`sh\ncargo test ${"--and-a-long-flag ".repeat(12)}\n\`\`\``,
    ].join("\n"),
    OPERATOR,
  );
  await open(page);
  await expect(page.getByRole("table")).toBeVisible();
  await page.getByText("<b onclick=").click();
  expect(await page.evaluate(() => "hacked" in window)).toBe(false);
  const wide = await page.evaluate(
    () => (document.querySelector(".from-the-end")?.scrollWidth ?? Infinity) > innerWidth,
  );
  expect(wide).toBe(false);
});
