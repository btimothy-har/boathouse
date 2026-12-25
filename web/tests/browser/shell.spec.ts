import { expect, test } from "./stand";
import { SKIPPER } from "./workspace";

test("every section opens and says which one it is", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Board");
  for (const [link, title] of [
    ["Waiting", "Waiting on you"],
    ["Channels", "Channels"],
    ["Agents", "Agents"],
    ["Settings", "Settings"],
    ["Board", "Board"],
  ] as const) {
    await page.getByRole("link", { name: link, exact: true }).click();
    await expect(page.getByRole("heading", { level: 1 })).toHaveText(title);
    await expect(page.getByRole("link", { name: link, exact: true })).toHaveAttribute(
      "aria-current",
      "page",
    );
    await expect(page).toHaveTitle(`${title} · Boathouse`);
  }
});

test("the title follows what is open, also on the way back to a list", async ({ page, server }) => {
  server.workspace.addPlace("/work/repo");
  server.workspace.addAgent("/work/repo", SKIPPER);
  for (const [list, open, title] of [
    ["Channels", "channels/1", "#general"],
    ["Agents", "agents/ag_1", "kestrel"],
  ] as const) {
    await page.goto(`/#/${open}`);
    await expect(page).toHaveTitle(`${title} · Boathouse`);
    await page.getByRole("link", { name: list, exact: true }).click();
    await expect(page).toHaveTitle(`${list} · Boathouse`);
  }
});

test("an unknown address says so and leads back", async ({ page }) => {
  await page.goto("/#/nowhere");
  await page.getByRole("link", { name: "Open the board" }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Board");
});

test("the sections stand at the side, and on a phone along the bottom", async ({ page }, {
  project,
}) => {
  await page.goto("/");
  const nav = await page.getByRole("navigation", { name: "Sections" }).boundingBox();
  const view = page.viewportSize();
  if (!nav || !view) throw new Error("nothing was laid out");
  if (project.name === "phone") {
    expect(nav.width).toBe(view.width);
    expect(nav.y + nav.height).toBeCloseTo(view.height, 0);
  } else {
    expect(nav.x).toBe(0);
    expect(nav.height).toBe(view.height);
  }
});

test("an address that changes as soon as the page is there still opens", async ({ page }) => {
  await page.addInitScript(() => {
    const watch = new MutationObserver(() => {
      if (!document.querySelector("h1")) return;
      watch.disconnect();
      location.hash = "#/agents";
    });
    watch.observe(document, { childList: true, subtree: true });
  });
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Agents");
});
