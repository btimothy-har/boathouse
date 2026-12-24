import { expect, test } from "./stand";

const heading = { level: 1 } as const;

test.describe("a browser that is not signed in", () => {
  test.use({ signedIn: false });

  test("is told how to sign in, and a good link opens the app", async ({ page }) => {
    await page.goto("/");
    await expect(page.getByRole("heading", heading)).toHaveText("Sign in to Boathouse");
    await expect(page.getByRole("alert")).toHaveCount(0);
    await page.goto("/sign-in?t=good");
    await expect(page.getByRole("heading", heading)).toHaveText("Board");
  });

  test("hears that a link did not work, once", async ({ page }) => {
    await page.goto("/sign-in?t=used");
    await expect(page.getByRole("alert")).toContainText("used already or is too old");
    await expect(page).not.toHaveURL(/sign-in/);
    await page.reload();
    await expect(page.getByRole("heading", heading)).toBeVisible();
    await expect(page.getByRole("alert")).toHaveCount(0);
  });

  test("is let in once the link was opened in another tab", async ({ page, context }) => {
    await page.goto("/");
    const check = page.getByRole("button", { name: "I have opened the link" });
    await check.click();
    await expect(page.getByRole("status")).toHaveText("This browser is not signed in yet.");
    await (await context.newPage()).goto("/sign-in?t=good");
    await check.click();
    await expect(page.getByRole("heading", heading)).toHaveText("Board");
  });
});

test("when the sign-in ends, every tab asks for a new one", async ({ page, context, server }) => {
  const other = await context.newPage();
  await page.goto("/");
  await other.goto("/");
  for (const tab of [page, other]) {
    await expect(tab.getByRole("heading", heading)).toHaveText("Board");
  }
  await expect.poll(() => server.feeds.size).toBe(1);
  server.endSessions();
  for (const tab of [page, other]) {
    await expect(tab.getByRole("heading", heading)).toHaveText("Sign in to Boathouse");
  }
});

test("says when the server is gone, and carries on when it is back", async ({ page, server }) => {
  await page.goto("/");
  await expect.poll(() => server.feeds.size).toBe(1);
  await server.stop();
  await expect(page.getByRole("status")).toContainText("Connection lost");
  await server.start();
  await expect(page.getByRole("status")).toHaveCount(0);
  await expect(page.getByRole("heading", heading)).toHaveText("Board");
});

test("two tabs share one feed, and the second takes over when the first closes", async ({
  page,
  context,
  server,
}) => {
  await page.goto("/");
  await expect.poll(() => server.feeds.size).toBe(1);
  const other = await context.newPage();
  await other.goto("/");
  await expect(other.getByRole("heading", heading)).toHaveText("Board");
  // Longer than a new tab waits before it would connect by itself.
  await other.waitForTimeout(500);
  const feeds = () => server.calls.filter((call) => call === "GET /api/v1/changes").length;
  expect(feeds()).toBe(1);
  await page.close();
  await expect.poll(feeds).toBe(2);
  await expect.poll(() => server.feeds.size).toBe(1);
});
