import { expect, type Page, test } from "@playwright/test";

const open = (page: Page, conversation = 1) =>
  page.goto(`/tests/browser/pieces.html#/channels/${conversation}`);
const composer = (page: Page) => page.getByRole("textbox", { name: "Write a post" });
const sent = (page: Page) => page.getByRole("list", { name: "Sent" }).getByRole("listitem");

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
  await page.getByRole("button", { name: "Send" }).click();
  await expect(sent(page)).toHaveText(["done"]);
  await expect(composer(page)).toHaveValue("");
  await page.reload();
  await expect(composer(page)).toHaveValue("");
});

test("a refused post keeps its text and shows the reason", async ({ page }) => {
  await open(page);
  await composer(page).fill("refuse");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.getByRole("alert")).toHaveText(
    "This channel is archived. Open it again first.",
  );
  await expect(composer(page)).toHaveValue("refuse");
});

test("sending again after a lost answer carries the same key, even after a reload", async ({
  page,
}) => {
  await open(page);
  const send = page.getByRole("button", { name: "Send" });
  await composer(page).fill("lose the answer");
  await send.click();
  await expect(page.getByRole("alert")).toBeVisible();
  const key = await sent(page).first().getAttribute("data-key");

  await page.reload();
  await send.click();
  await expect(sent(page)).toHaveAttribute("data-key", key ?? "none");

  await composer(page).fill("something else");
  await send.click();
  await expect(sent(page).nth(1)).not.toHaveAttribute("data-key", key ?? "none");
});

test("Enter sends with a keyboard and starts a new line on a phone", async ({ page }, info) => {
  await open(page);
  await composer(page).fill("one");
  await composer(page).press("Enter");
  if (info.project.name === "phone") {
    await expect(composer(page)).toHaveValue("one\n");
    await expect(sent(page)).toHaveCount(0);
  } else {
    await expect(sent(page)).toHaveText(["one"]);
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

test("long code and tables scroll by themselves, never the page", async ({ page }) => {
  await open(page);
  await expect(page.getByRole("table")).toBeVisible();
  const { scroll, width } = await page.evaluate(() => ({
    scroll: Math.max(
      document.documentElement.scrollWidth,
      document.querySelector(".page-body")?.scrollWidth ?? 0,
    ),
    width: innerWidth,
  }));
  expect(scroll).toBeLessThanOrEqual(width);
});

test("markup in a text stays text", async ({ page }) => {
  await open(page);
  await page.getByText('<b onclick="window.hacked = true">').click();
  expect(await page.evaluate(() => "hacked" in window)).toBe(false);
});
