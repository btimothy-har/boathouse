import { expect, type Page, test } from "./stand";

const PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
  "base64",
);
const picture = { name: "the board.png", mimeType: "image/png", buffer: PNG };
const notes = { name: "notes.txt", mimeType: "text/plain", buffer: Buffer.from("Mind the tea.") };

const choose = (page: Page, ...files: (typeof picture)[]) =>
  page.getByLabel("Files to attach").setInputFiles(files);
const posts = (page: Page) => page.getByRole("list", { name: "Posts" }).locator(".post");
const written = (page: Page) => page.locator(".composer").getByRole("list", { name: "Files" });
/** Those that the server has. One on its way cannot be taken out. */
const arrived = (page: Page) => page.getByRole("button", { name: /^Take out/ });
const send = (page: Page) => page.getByRole("button", { name: "Send" });

test.beforeEach(async ({ page, server }) => {
  server.workspace.addWorksite("/work/repo");
  await page.goto("/#/channels/1");
});

test("files go with a message, also without words, and stay in the draft until then", async ({
  page,
  server,
}) => {
  await choose(page, picture, notes);
  await expect(arrived(page)).toHaveCount(2);
  await page.reload();
  await expect(arrived(page)).toHaveCount(2);
  await send(page).click();
  await expect(posts(page)).toHaveCount(1);
  await expect(written(page)).toHaveCount(0);

  const image = posts(page).locator("img");
  await expect.poll(() => image.evaluate((one: HTMLImageElement) => one.naturalWidth)).toBe(1);
  const saved = page.waitForEvent("download");
  await posts(page)
    .getByRole("link", { name: /notes\.txt/ })
    .click();
  expect((await saved).suggestedFilename()).toBe("notes.txt");
  expect(server.workspace.conversations[0]?.posts[0]?.attachments).toHaveLength(2);
});

test("a file can be taken out, pasted and dropped", async ({ page }) => {
  await choose(page, picture, notes);
  await page.getByRole("button", { name: "Take out the board.png" }).click();
  await expect(arrived(page)).toHaveCount(1);
  for (const kind of ["paste", "drop"]) {
    await page.getByRole("textbox", { name: "Write in #general" }).evaluate((box, kind) => {
      const data = new DataTransfer();
      data.items.add(new File(["x"], `${kind}.txt`));
      const init = { bubbles: true, cancelable: true };
      box.dispatchEvent(
        kind === "paste"
          ? new ClipboardEvent(kind, { ...init, clipboardData: data })
          : new DragEvent(kind, { ...init, dataTransfer: data }),
      );
    }, kind);
    await expect(written(page)).toContainText(`${kind}.txt`);
  }
  await send(page).click();
  await expect(posts(page).last().getByRole("link")).toHaveCount(3);
});

test("a file that cannot go is named, and the others still go", async ({ page, server }) => {
  await choose(page, { ...notes, name: "empty.txt", buffer: Buffer.alloc(0) }, notes);
  await expect(page.getByRole("alert")).toHaveText("empty.txt is empty, or a folder.");
  await expect(arrived(page)).toHaveCount(1);
  // The server kept it for a day only.
  server.workspace.files.clear();
  await send(page).click();
  await expect(page.getByRole("alert")).toHaveText("a file is gone: choose it again");
  await page.getByRole("button", { name: "Take out notes.txt" }).click();
  await choose(page, notes);
  await send(page).click();
  await expect(posts(page)).toHaveCount(1);
});

test("a file that was cleared away keeps its name and has no link", async ({ page, server }) => {
  const { id } = server.workspace.keep("old.txt", Buffer.from("x"));
  const post = server.workspace.post(1, "", undefined, null, [], [id]);
  for (const file of post.attachments) file.removed_at = Date.now();
  await page.reload();
  await expect(posts(page).last()).toContainText("old.txt");
  await expect(posts(page).last()).toContainText("No longer kept");
  await expect(posts(page).last().getByRole("link")).toHaveCount(0);
});

test("a comment on a ticket stays open while a file is chosen for it", async ({ page, server }) => {
  const { workspace } = server;
  workspace.file({ worksite: "/work/repo", title: "Talk", body: "About tea.", key: "1" });
  await page.goto("/#/tickets/1?worksite=%2Fwork%2Frepo");
  await page.getByRole("button", { name: "Add a comment" }).click();
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "Attach files" }).click();
  await (await chooser).setFiles(notes);
  await expect(written(page)).toContainText("notes.txt");
  await send(page).click();
  await expect(
    posts(page)
      .last()
      .getByRole("link", { name: /notes\.txt/ }),
  ).toBeVisible();
});
