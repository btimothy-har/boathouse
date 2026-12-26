import { fill } from "../prototype/sample";
import { expect, expectToFit, type Page, test } from "./stand";

const SHOP = "/work/tea-shop";
/**
 * The app takes the machine's own font, and Linux's is wider than a Mac's. What is about room is tried with
 * a wide one, so that it holds on both: Verdana and DejaVu Sans are about as wide as each other.
 */
const WIDE_FONT = 'body { font-family: Verdana, "DejaVu Sans", sans-serif !important; }';
const TEXT = { Small: 1, Normal: 1.1, Large: 1.25, Larger: 1.4 };
const SPACING = {
  desktop: { Tight: 1, Normal: 1.35, Roomy: 1.75 },
  phone: { Tight: 1, Normal: 1.2, Roomy: 1.45 },
};

/** Several kinds of text and several distances on the settings page, in pixels. */
const measure = (page: Page) =>
  page.evaluate(() => {
    const px = (selector: string, property: string) => {
      const found = document.querySelector(selector);
      if (!found) throw new Error(`nothing is ${selector}`);
      return Number.parseFloat(getComputedStyle(found).getPropertyValue(property));
    };
    return {
      text: {
        title: px(".page-head h1", "font-size"),
        heading: px("#settings-look", "font-size"),
        words: px(".settings-group .quiet", "font-size"),
        section: px(".sections a", "font-size"),
        step: px(".look-steps .chip", "font-size"),
        hint: px(".field-hint", "font-size"),
      },
      distances: {
        page: px(".settings", "padding-left"),
        group: px(".settings-group", "margin-bottom"),
        bar: px(".sections", "row-gap"),
        step: px(".look-steps .chip", "padding-left"),
        field: px(".field", "margin-bottom"),
      },
    };
  });

/** The same at factor 1, which is how the app was before there was a choice. */
const TODAY = {
  text: { title: 17, heading: 17, words: 15, section: 11, step: 13, hint: 13 },
  distances: { page: 20, group: 20, bar: 4, step: 10, field: 14 },
};

async function expectLook(page: Page, text: number, spacing: number): Promise<void> {
  const now = await measure(page);
  for (const [kind, factor] of [
    ["text", text],
    ["distances", spacing],
  ] as const) {
    for (const [name, today] of Object.entries(TODAY[kind])) {
      const found = (now[kind] as Record<string, number>)[name];
      expect(found, `${kind}: ${name} at factor ${factor}`).toBeCloseTo(today * factor, 1);
    }
  }
}

const step = (page: Page, group: string, name: string) =>
  page.getByRole("group", { name: group }).getByRole("button", { name, exact: true });

test("text size and spacing each scale all of their kind, at once and after a reload", async ({
  page,
  server,
}, { project }) => {
  const spacing = SPACING[project.name as keyof typeof SPACING];
  server.workspace.addWorksite(SHOP);
  await page.goto("/#/settings");

  // A browser that has chosen nothing.
  await expect(step(page, "Text size", "Normal")).toHaveAttribute("aria-pressed", "true");
  await expect(step(page, "Spacing", "Normal")).toHaveAttribute("aria-pressed", "true");
  await expectLook(page, TEXT.Normal, spacing.Normal);

  // Each step by itself.
  for (const [name, factor] of Object.entries(TEXT)) {
    await step(page, "Text size", name).click();
    await expectLook(page, factor, spacing.Normal);
  }
  await step(page, "Text size", "Normal").click();
  for (const [name, factor] of Object.entries(spacing)) {
    await step(page, "Spacing", name).click();
    await expectLook(page, TEXT.Normal, factor);
  }

  await step(page, "Text size", "Larger").click();
  await page.reload();
  await expect(step(page, "Text size", "Larger")).toHaveAttribute("aria-pressed", "true");
  await expect(step(page, "Spacing", "Roomy")).toHaveAttribute("aria-pressed", "true");
  await expectLook(page, TEXT.Larger, spacing.Roomy);
});

for (const spacing of ["tight", "normal", "roomy"]) {
  test(`the largest text with ${spacing} spacing breaks nothing`, async ({ page, server }) => {
    fill(server.workspace);
    await page.addInitScript((chosen) => {
      localStorage.setItem("hopper:text", "larger");
      localStorage.setItem("hopper:spacing", chosen);
    }, spacing);

    await page.goto("/#/channels");
    await page.addStyleTag({ content: WIDE_FONT });
    // A count stays on the corner of its icon: no taller than it, and clear of most of it.
    const badged = page.locator(".sections a:has(.unread)");
    await expect(badged.first()).toBeVisible();
    for (const link of await badged.all()) {
      const icon = await link.locator(".icon").boundingBox();
      const badge = await link.locator(".unread").boundingBox();
      if (!icon || !badge) throw new Error("no icon or no count");
      expect(badge.height).toBeLessThanOrEqual(icon.height);
      expect(badge.x).toBeGreaterThanOrEqual(icon.x + icon.width * 0.75);
    }
    // The + that opens a channel is on the line of what stands beside it. It is the sign that is measured:
    // a button too small for it stays in line while the sign drops out below.
    const head = page.locator(".worksite-group header").first();
    const middle = (selector: string) =>
      head.locator(selector).evaluate((part) => {
        const range = document.createRange();
        range.selectNodeContents(part);
        const words = document.createTreeWalker(part, NodeFilter.SHOW_TEXT);
        let last: Node | null = null;
        while (words.nextNode()) last = words.currentNode;
        if (last) range.selectNodeContents(last);
        const box = range.getBoundingClientRect();
        return box.y + box.height / 2;
      });
    const line = await middle(".presence");
    expect(Math.abs((await middle(".icon-button")) - line), "the + is off its line").toBeLessThan(
      3,
    );
    expect(Math.abs((await middle(".category")) - line), "the name is off its line").toBeLessThan(
      3,
    );
    await expectToFit(page, "channels");

    await page.goto("/#/board");
    await page.addStyleTag({ content: WIDE_FONT });
    await expect(page.locator(".card").first()).toBeVisible();
    const over = await page
      .locator(".board")
      .evaluate((board) => board.scrollWidth - board.clientWidth);
    expect(over, "the board scrolls sideways").toBeLessThanOrEqual(0);
    await expectToFit(page, "board");

    for (const hash of ["channels/1", `tickets/2?worksite=${encodeURIComponent(SHOP)}`]) {
      await page.goto(`/#/${hash}`);
      await page.addStyleTag({ content: WIDE_FONT });
      await expectToFit(page, hash);
    }
    await page.goto("/#/settings");
    await page.addStyleTag({ content: WIDE_FONT });
    await expect(page.getByRole("heading", { name: "Look" })).toBeVisible();
    await expectToFit(page, "settings");
  });
}

const LARGEST: Record<string, string> = { "hopper:text": "larger", "hopper:spacing": "roomy" };

// Between a phone and a desktop the side bars leave a page the least room, so widths in between are tried.
for (const [what, chosen] of [
  ["nothing chosen", {} as Record<string, string>],
  ["the largest of both", LARGEST],
] as const) {
  test(`no page is wider than its window with ${what}`, async ({ page, server }, { project }) => {
    test.skip(project.name === "phone", "the widths are set here");
    fill(server.workspace);
    await page.addInitScript((held) => {
      for (const [name, value] of Object.entries(held)) localStorage.setItem(name, value);
    }, chosen);
    const shop = encodeURIComponent(SHOP);
    for (const hash of [
      "channels",
      "channels/1",
      "board",
      `tickets/2?worksite=${shop}`,
      "settings",
      "agents",
      "agents/ag_1",
      "agents/ag_2",
    ]) {
      await page.goto(`/#/${hash}`);
      await page.addStyleTag({ content: WIDE_FONT });
      await expect(page.locator(".page-head h1, .sidebar-title").first()).toBeAttached();
      await expect(page.locator(".loading")).toHaveCount(0);
      for (const width of [320, 393, 768, 800, 900, 1089, 1280]) {
        await page.setViewportSize({ width, height: 800 });
        const at = `${hash} at ${width}px`;
        await expectToFit(page, at);
        const found = await page.evaluate(() => {
          const root = document.documentElement;
          const title = [...document.querySelectorAll(".page-head h1")].find(
            (one) => one.getClientRects().length > 0,
          );
          return {
            over: root.scrollWidth - root.clientWidth,
            // A short title is whole, and a long one keeps enough to tell it by.
            cut: title ? Math.min(title.scrollWidth, 80) - title.clientWidth : 0,
          };
        });
        expect(found.over, `${at} scrolls sideways`).toBeLessThanOrEqual(0);
        expect(found.cut, `${at}: the title is squeezed`).toBeLessThanOrEqual(0);
      }
    }
  });
}

for (const [what, chosen, namesWhole] of [
  ["nothing chosen", {} as Record<string, string>, true],
  ["the largest of both", LARGEST, false],
] as const) {
  test(`a card keeps its number whole with ${what}`, async ({ page, server }, { project }) => {
    test.skip(project.name === "phone", "the widths are set here");
    const { workspace } = server;
    for (const name of ["field-notes", "hopper-server"]) {
      workspace.addWorksite(`/work/${name}`, name);
      workspace.file(
        { worksite: `/work/${name}`, title: "A ticket", body: "Words.", labels: [], parent: null },
        { kind: "human" },
      );
      // What `file` gives back is a copy, so the number is set on the ticket that the stand-in holds.
      Object.assign(workspace.tickets.at(-1) ?? {}, { number: 142 });
    }
    await page.addInitScript((held) => {
      for (const [name, value] of Object.entries(held)) localStorage.setItem(name, value);
    }, chosen);
    await page.goto("/#/board");
    await page.addStyleTag({ content: WIDE_FONT });
    await expect(page.locator(".card")).toHaveCount(2);
    for (const width of [768, 1024, 1280]) {
      await page.setViewportSize({ width, height: 800 });
      for (const head of await page.locator(".card-head").all()) {
        const found = await head.evaluate((part) => {
          const number = part.querySelector(":scope > span:last-child");
          const name = part.querySelector(".worksite-name");
          if (!number || !name) throw new Error("no number or no name");
          const range = document.createRange();
          range.selectNodeContents(number);
          return {
            lines: new Set([...range.getClientRects()].map((box) => Math.round(box.y))).size,
            cut: name.scrollWidth - name.clientWidth,
            name: name.textContent,
            number: number.textContent,
          };
        });
        expect(found.number, `the number beside ${found.name}`).toBe("#142");
        expect(found.lines, `the number beside ${found.name} at ${width}px`).toBe(1);
        if (namesWhole) expect(found.cut, `${found.name} is cut at ${width}px`).toBe(0);
      }
    }
  });
}
