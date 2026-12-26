import { addWorksite, CORE, expect, type Page, tell, test, write } from "./hopper";

const PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
  "base64",
);
const picture = { name: "the board.png", mimeType: "", buffer: PNG };
const notes = { name: "notes.txt", mimeType: "", buffer: Buffer.from("Mind the green tea.") };

const play = (script: { steps?: unknown[]; say?: string }) => `PLAY ${JSON.stringify(script)}`;

const post = (page: Page) => page.getByRole("list", { name: "Posts" }).locator(".post").last();

test("files arrive as they were sent, and a page among them is saved and not opened", async ({
  page,
  hopper,
}) => {
  await addWorksite(page, hopper, await hopper.repository());
  await page.goto("/#/channels");
  await page.getByRole("link", { name: /general/ }).click();
  const html = { name: "page.html", mimeType: "text/html", buffer: Buffer.from("<p>Hello</p>") };
  await page.getByLabel("Files to attach").setInputFiles([picture, notes, html]);
  await expect(page.getByRole("button", { name: /^Take out/ })).toHaveCount(3);
  await page.reload();
  await page.getByRole("button", { name: "Send" }).click();
  const files = post(page).getByRole("list", { name: "Files" });
  await expect(files.getByRole("listitem")).toHaveCount(3);
  const image = files.locator("img");
  await expect.poll(() => image.evaluate((one: HTMLImageElement) => one.naturalWidth)).toBe(1);
  for (const name of ["notes.txt", "page.html"]) {
    const saved = page.waitForEvent("download");
    await files.getByRole("link", { name }).click();
    expect((await saved).suggestedFilename()).toBe(name);
  }
});

test.describe("in a real core", () => {
  test.use({ agents: "in a core" });
  test.skip(!CORE, "HOPPER_TEST_CORE does not name a program that keeps terminals");

  test("an agent that reads a post is told where its files are", async ({ page, hopper }) => {
    await addWorksite(page, hopper, await hopper.repository());
    await page.goto("/#/channels");
    await page.getByRole("link", { name: /general/ }).click();
    await page.getByLabel("Files to attach").setInputFiles([notes]);
    await expect(page.getByRole("button", { name: "Take out notes.txt" })).toBeVisible();
    await write(page, "Here are my notes.");
    await expect(post(page).getByRole("link", { name: /notes\.txt/ })).toBeVisible();
    await page.goto("/#/agents");
    await page.getByRole("link", { name: /^Foreman/ }).click();
    const session = page.getByRole("list", { name: "Session", exact: true });
    await expect(session).toContainText("1 from the person", { timeout: 30_000 });
    await tell(page, "Foreman", play({ steps: [{ call: { tool: "read_posts", arguments: {} } }] }));
    await expect(session).toContainText(/attachments\/at_\w+/, { timeout: 30_000 });
    await expect(session).toContainText("notes.txt");
  });
});
