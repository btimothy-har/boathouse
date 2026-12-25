import type { Boathouse } from "./boathouse";
import { CORE, expect, type Page, test } from "./boathouse";

type Step = { call: { tool: string; arguments: object } } | { write: string } | { wait: number };
const call = (tool: string, args: object): Step => ({ call: { tool, arguments: args } });
/** The words that make the fake engine do these steps, and then say something. */
const play = (steps: Step[], say?: string) => `PLAY ${JSON.stringify({ steps, say })}`;
/** The same for a Checker. It follows the script in the criteria of the step that it checks. */
const finds = (report: { blocking?: string[]; fixes?: object[] }) =>
  play([], JSON.stringify({ blocking: [], suggestions: [], fixes: [], ...report }));
const HOUR = 60 * 60 * 1000;

const endStep = (result: string) => call("end_step", { result });
const answerB1 = (answer: "fixed" | "declined", text: string) =>
  call("answer_items", { answers: [{ item: "B1", answer, text }] });

const about = (page: Page) => page.getByRole("region", { name: "About this agent" });
const card = (page: Page) => page.getByRole("region", { name: "The plan of kestrel waits" });
const steps = (page: Page) => page.getByRole("region", { name: "Steps" }).locator("details");

async function tell(page: Page, name: string, text: string) {
  await page.goto("/#/agents");
  await page.getByRole("link", { name: new RegExp(`^${name}`) }).click({ timeout: 30_000 });
  await page.getByRole("textbox", { name: `Write to ${name}` }).fill(text);
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.getByRole("textbox")).toHaveValue("");
}

/** What the person answers a held plan with, under Waiting on you. */
async function answer(page: Page, name: string, text = "") {
  await card(page).getByRole("button", { name }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("textbox").fill(text);
  await dialog.getByRole("button", { name }).click();
  await expect(dialog).toHaveCount(0);
}

async function openPlan(page: Page) {
  await page.goto("/#/agents");
  await page.getByRole("link", { name: /^kestrel/ }).click();
  await about(page)
    .getByRole("link", { name: /^Float plan/ })
    .click();
}

/** A dock with a Skipper that has claimed a ticket and filed a plan with these criteria, one step for each. */
async function planned(page: Page, boathouse: Boathouse, criteria: string[]) {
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
  const files = play([
    call("act_on_ticket", { number: 1, action: "claim" }),
    call("file_plan", {
      goals: ["Sums are right"],
      tickets: [1],
      steps: criteria.map((one, index) => ({
        kind: "build",
        goal: `Sum ${index + 1}`,
        criteria: [one],
      })),
    }),
  ]);
  await tell(
    page,
    "Dockmaster",
    play([
      call("file_ticket", { title: "Add it up", body: "What is 2 + 2?" }),
      call("act_on_ticket", { number: 1, action: "promote" }),
      call("open_boat", { boat: "kestrel" }),
      call("assign_ticket", { number: 1, boat: "kestrel", text: files }),
    ]),
  );
  await page.goto("/#/agents");
  await page.getByRole("link", { name: /^kestrel #1/ }).click({ timeout: 30_000 });
  await expect(about(page).getByRole("link", { name: /^Float plan/ })).toContainText("Under way", {
    timeout: 30_000,
  });
}

test.use({ agents: "in a core" });
test.skip(!CORE, "BOATHOUSE_TEST_CORE does not name a program that keeps terminals");

test("a plan with a planted bug is held, and goes on when the person has it fixed", async ({
  page,
  boathouse,
}) => {
  await planned(page, boathouse, [finds({ blocking: ["2 + 2 is not 5"] })]);
  await tell(page, "kestrel", play([endStep("It is 5.")]));
  await openPlan(page);
  // What it found is in the criterion too, since that is the Checker's script. Only the finding has a number.
  await expect(steps(page).first()).toContainText("B1 Must be fixed", { timeout: 30_000 });
  await tell(page, "kestrel", play([answerB1("declined", "I like 5."), endStep("It is 5.")]));

  await page.getByRole("link", { name: /^Waiting.*1/ }).click({ timeout: 30_000 });
  // The link counts the Skipper that has stopped until the plan is held.
  await expect(card(page)).toContainText("2 + 2 is not 5", { timeout: 30_000 });
  await expect(card(page)).toContainText("I like 5.");
  // What the person says is the script for the Skipper's fix, and that one for the Checker's second look.
  const holds = finds({ fixes: [{ item: "B1", fixed: true, remark: "It is 4 now" }] });
  await answer(page, "Have it fixed", play([answerB1("fixed", holds), endStep("It is 4.")]));
  await expect(card(page)).toHaveCount(0);

  await openPlan(page);
  await expect(steps(page).first()).toContainText("Passed its check", { timeout: 30_000 });
  await steps(page).first().locator("summary").click();
  await expect(steps(page).first()).toContainText("It is 4 now");
  await expect(page.getByText("Finished", { exact: true })).toBeVisible();
});

test("a Checker that crashes or runs too long never counts as a pass", async ({
  page,
  boathouse,
}) => {
  await planned(page, boathouse, [play([], "I crashed"), play([{ wait: HOUR + 60_000 }])]);
  await tell(page, "kestrel", play([endStep("One.")]));
  await page.goto("/#/waiting");
  await expect(card(page)).toContainText("Step 1 of 2", { timeout: 30_000 });
  await expect(card(page)).toContainText("The check did not run to its end");
  await answer(page, "Let it through unchecked", "I looked myself.");
  await expect(card(page)).toHaveCount(0);

  await tell(page, "kestrel", play([endStep("Two.")]));
  await page.goto("/#/waiting");
  await expect(card(page)).toContainText("Step 2 of 2", { timeout: 30_000 });
  await expect(card(page)).toContainText("in time");
  await answer(page, "Check again");
  // The second check runs too long as well, so the plan is held again and not passed.
  await openPlan(page);
  await expect(page.getByRole("region", { name: "Waits for an answer" })).toBeVisible({
    timeout: 30_000,
  });
  await expect(steps(page).nth(0)).toContainText("Not passed, let through by you");
  await expect(steps(page).nth(1)).toContainText("Waits for an answer");
  await expect(page.getByText("Passed its check")).toHaveCount(0);
});
