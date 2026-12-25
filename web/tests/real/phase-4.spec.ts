import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { CORE, expect, type Page, test } from "./boathouse";

type Step = { call: { tool: string; arguments: object } } | { write: string };
const call = (tool: string, args: object): Step => ({ call: { tool, arguments: args } });
/** The words of a post that make the fake engine do these steps, and then say something. */
const play = (steps: Step[], say?: string) => `PLAY ${JSON.stringify({ steps, say })}`;

const git = async (cwd: string, ...args: string[]) => {
  const who = ["-c", "user.name=T", "-c", "user.email=t@example.net"];
  return (await promisify(execFile)("git", [...who, ...args], { cwd })).stdout.trim();
};
const about = (page: Page) => page.getByRole("region", { name: "About this agent" });
const openAgent = async (page: Page, name: string) => {
  await page.goto("/#/agents");
  await page.getByRole("link", { name: new RegExp(`^${name}`) }).click();
};
const tellDockmaster = async (page: Page, text: string) => {
  await openAgent(page, "Dockmaster");
  await page.getByRole("textbox", { name: "Write to Dockmaster" }).fill(text);
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.getByRole("textbox")).toHaveValue("");
};

test.use({ agents: "in a core" });
test.skip(!CORE, "BOATHOUSE_TEST_CORE does not name a program that keeps terminals");

test("one ticket goes from filed to merged, and the person only uses the browser", async ({
  page,
  boathouse,
}) => {
  const repository = await boathouse.repository();
  await page.goto(await boathouse.run("link"));
  await page.getByRole("button", { name: "Add a place" }).click();
  await page.getByLabel(/^Folder/).fill(repository);
  await page.getByRole("button", { name: "Add", exact: true }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await page.goto("/#/agents");
  await page.getByRole("button", { name: "Open a dock" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Open" }).click();
  await expect(about(page)).toContainText("Idle", { timeout: 30_000 });

  const claims = play([call("act_on_ticket", { number: 1, action: "claim" })]);
  await tellDockmaster(
    page,
    play([
      call("file_ticket", { title: "Show the queue", body: "Nobody can see it." }),
      call("act_on_ticket", { number: 1, action: "promote" }),
      call("open_boat", { boat: "kestrel" }),
      call("assign_ticket", { number: 1, boat: "kestrel", text: claims }),
    ]),
  );

  await page.goto("/#/agents");
  await expect(page.getByRole("link", { name: /^kestrel #1/ })).toBeVisible({ timeout: 30_000 });
  await openAgent(page, "kestrel");
  await about(page).getByText("Tickets and working copy").click();
  const copy = about(page).locator("dd code");
  const branch = await copy.nth(0).innerText();
  const folder = await copy.nth(1).innerText();
  const asks = play([call("ask_person", { ticket: 1, text: "It is done. Shall I merge it?" })]);
  await page
    .getByRole("textbox", { name: "Write to kestrel" })
    .fill(
      play([
        { write: `${folder}/queue.txt` },
        call("act_on_ticket", { number: 1, action: "finish", text: "It is done." }),
      ]),
    );
  await page.getByRole("button", { name: "Send" }).click();
  // Without the ticket in hand. Until then an ended turn reads "Stopped with open work".
  await expect(about(page)).toContainText(/Idle|Turn ended/, { timeout: 30_000 });
  // The Dockmaster is told only how many updates wait, and the fake engine follows nothing but a script.
  await tellDockmaster(page, asks);
  await page.getByRole("link", { name: /^Waiting.*1/ }).click({ timeout: 30_000 });
  const card = page.getByRole("region", { name: "Asked in #1 Show the queue" });
  await expect(card).toContainText("Shall I merge it?");
  const note = call("write_note", { text: "The person merges on a yes.", standing_rule: true });
  await card.getByRole("textbox").fill(play([note], "Then it gets merged."));
  await card.getByRole("button", { name: "Send" }).click();
  await expect(page.getByText("Nothing waits for you")).toBeVisible();

  // The fake engine has no shell, so the test does here what a Skipper does with git.
  await git(folder, "add", "queue.txt");
  await git(folder, "commit", "-q", "-m", "Show the queue");
  await git(repository, "merge", "-q", "--no-ff", "-m", "Merge the queue", branch);

  await tellDockmaster(
    page,
    play([
      call("act_on_ticket", { number: 1, action: "close", reason: "merged" }),
      call("close_boat", { boat: "kestrel" }),
    ]),
  );
  // A phone shows the list only while no agent is open.
  await page.goto("/#/agents");
  await expect(page.getByRole("link", { name: /^Dockmaster/ })).toBeVisible();
  await expect(page.getByRole("link", { name: /^kestrel/ })).toHaveCount(0, { timeout: 30_000 });
  await openAgent(page, "Dockmaster");
  await page.getByRole("button", { name: "Notes" }).click();
  await expect(page.getByRole("list", { name: "Notes" })).toContainText("merges on a yes");
  await page.goto(`/#/tickets/1?place=${encodeURIComponent(repository)}`);
  const facts = page.getByRole("complementary", { name: "About this ticket" });
  await expect(facts).toContainText("ClosedMerged");
  await expect(page.getByRole("list", { name: "Posts" })).toContainText("kestrel claimed it");
  expect(await git(repository, "ls-files")).toContain("queue.txt");
  await page.goto("/#/waiting");
  await expect(page.getByText("Nothing waits for you")).toBeVisible();
});
