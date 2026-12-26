import { expect, type Page, test } from "./stand";
import { FOREMAN, type Workspace } from "./workspace";

const REPO = "/work/repo";
const posts = (page: Page) => page.getByRole("list", { name: "Posts" });
const post = (page: Page, number: number) =>
  posts(page).getByText(`Post number ${number}.`, { exact: true });
const newest = (page: Page) => page.getByRole("button", { name: /unread|Newest/ });

test.beforeEach(({ server }) => {
  server.workspace.addWorksite(REPO);
  server.workspace.addAgent(REPO, FOREMAN);
  for (let number = 1; number <= 130; number += 1) {
    server.workspace.post(1, `Post number ${number}.`, FOREMAN);
  }
});

const general = (workspace: Workspace) => workspace.conversations.find(({ id }) => id === 1);

/** The person has read all but the newest `unread` posts. */
const leave = ({ workspace }: { workspace: Workspace }, unread: number) => {
  const found = general(workspace);
  if (found) found.read_through = found.posts.at(-1 - unread)?.id ?? 0;
};

for (const unread of [30, 110]) {
  test(`a channel opens at the first of ${unread} unread posts, and a button leads to the newest`, async ({
    page,
    server,
  }) => {
    leave(server, unread);
    await page.goto("/#/channels/1");
    const first = post(page, 131 - unread);
    await expect(first).toBeInViewport();
    await expect(page.getByText("New", { exact: true })).toBeInViewport();
    await expect(post(page, 130)).not.toBeInViewport();
    // Nothing is read before its end was seen.
    await expect(newest(page)).toContainText(`${unread} unread`);
    // What comes in meanwhile does not move the page.
    await expect.poll(() => server.feeds.size).toBe(1);
    server.workspace.post(1, "One more.", FOREMAN);
    await expect(newest(page)).toContainText(`${unread + 1} unread`);
    await expect(first).toBeInViewport();

    await newest(page).click();
    await expect(posts(page).getByText("One more.")).toBeInViewport();
    await expect(newest(page)).toHaveCount(0);
    await expect.poll(() => general(server.workspace)?.read_through).toBe(131);
  });
}

test("a channel with nothing unread opens at the newest post, and the button is there further up", async ({
  page,
  server,
}) => {
  leave(server, 0);
  await page.goto("/#/channels/1");
  await expect(post(page, 130)).toBeInViewport();
  await expect(newest(page)).toHaveCount(0);
  await post(page, 90).scrollIntoViewIfNeeded();
  await expect(newest(page)).toHaveText(/^Newest/);
  await newest(page).click();
  await expect(post(page, 130)).toBeInViewport();
});

test("a few unread posts that fit on the screen are read at once", async ({ page, server }) => {
  leave(server, 2);
  await page.goto("/#/channels/1");
  await expect(page.getByText("New", { exact: true })).toBeInViewport();
  await expect(post(page, 130)).toBeInViewport();
  await expect(newest(page)).toHaveCount(0);
  await expect.poll(() => general(server.workspace)?.read_through).toBe(130);
});
