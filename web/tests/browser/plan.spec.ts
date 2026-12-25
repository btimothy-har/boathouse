import type { Plan, Step } from "../../src/wire";
import { expect, type Page, test } from "./stand";
import type { StandIn } from "./stand-in";
import { OPERATOR } from "./workspace";

const REPO = "/work/repo";

const step = (goal: string, more: Partial<Step> = {}): Step => ({
  kind: "build",
  goal,
  criteria: [`${goal} works`],
  result: null,
  looks: 0,
  look_due: true,
  items: [],
  checks: [],
  ended: null,
  ...more,
});

const BUG = {
  id: "B1",
  text: "It breaks on an **empty queue**.",
  evidence: { seen: "reproduced", how: "Run `queue --empty`." },
  remark: null,
  state: "declined",
  answer: "The queue is never empty.",
} as const;

const CHECKS = [
  { number: 1, used: [] },
  {
    number: 2,
    used: [{ model: "m-5", input: 2000, output: 1300, cache_read: 240_000, cache_write: 8000 }],
  },
];

/** Held because the Operator will not fix a bug in its second step. */
function heldPlan({ workspace }: StandIn, more: Partial<Plan> = {}): Plan {
  workspace.addPlace(REPO);
  workspace.addAgent(REPO, OPERATOR);
  return workspace.addPlan(REPO, OPERATOR, {
    steps: [
      step("Read the ranks", { ended: { how: "passed" } }),
      step("Show the queue", {
        result: "The board reads them.",
        looks: 1,
        items: [BUG],
        checks: CHECKS,
      }),
      step("Move a card"),
    ],
    stage: "held",
    hold: 3,
    because: { kind: "declined" },
    ...more,
  } as Partial<Plan>);
}

const hold = (page: Page) => page.getByRole("region", { name: "Waits for an answer" });
const steps = (page: Page) => page.getByRole("region", { name: "Steps" }).locator("details");
const send = (page: Page, name: string) =>
  page.getByRole("dialog").getByRole("button", { name, exact: true }).click();

test("a held plan is found from its agent, shows the bug, and goes on when it is answered", async ({
  page,
  server,
}) => {
  const plan = heldPlan(server);
  await page.goto("/#/agents/ag_1");
  await page.getByRole("link", { name: "Plan Waits for an answer" }).click();
  await expect(page.getByRole("heading", { level: 1 }).last()).toHaveText("Plan of kestrel");
  await expect(hold(page)).toContainText("It breaks on an empty queue.");
  await expect(hold(page)).toContainText("The Checker ran it and saw it");
  await expect(hold(page)).toContainText("Run queue --empty.");
  await expect(hold(page)).toContainText("The queue is never empty.");
  await expect(steps(page).nth(0)).toContainText("Passed its check");
  await expect(steps(page).nth(0)).not.toHaveAttribute("open");
  await expect(steps(page).nth(1)).toHaveAttribute("open");
  await expect(steps(page).nth(2)).toContainText("Later");
  const checks = steps(page).nth(1).getByRole("listitem");
  await expect(checks.filter({ hasText: "The engine did not say." })).toHaveCount(1);
  await expect(
    checks.filter({ hasText: "m-5 read 250k tokens (240k from its cache) and wrote 1.3k" }),
  ).toHaveCount(1);

  await hold(page).getByRole("button", { name: "Let it be" }).click();
  await page.getByRole("textbox", { name: /^What to tell the Operator/ }).fill("Fine for now.");
  await send(page, "Let it be");
  await expect(hold(page)).toHaveCount(0);
  // It did not pass, and never reads as if it had.
  await expect(steps(page).nth(1)).toContainText("Not passed, let through by you");
  await expect(steps(page).nth(2)).toHaveAttribute("open");
  expect(plan.steps[1]?.ended).toEqual({ how: "approved", by: "person", text: "Fine for now." });
});

test("an answer to a hold that is over is refused, and its words are kept", async ({
  page,
  server,
}) => {
  const plan = heldPlan(server);
  await page.goto(`/#/plans/${plan.id}`);
  await expect.poll(() => server.feeds.size).toBe(1);
  await hold(page).getByRole("button", { name: "Let it be" }).click();
  await page.getByRole("textbox", { name: /^What to tell the Operator/ }).fill("Fine for now.");
  // The page hears of the new hold while the form is open. What is approved is still the old one.
  server.workspace.setPlan(plan.id, {
    stage: "held",
    hold: 4,
    because: { kind: "check_failed", why: "The Checker took too long." },
  });
  await expect(page.getByText("The Checker took too long.")).toBeAttached();
  await send(page, "Let it be");
  await expect(page.getByRole("dialog").getByRole("alert")).toContainText("read it again");
  await expect(page.getByRole("textbox", { name: /^What to tell/ })).toHaveValue("Fine for now.");
  expect(plan.stage).toBe("held");
  expect(plan.steps[1]?.ended).toBeNull();
});

test("a check that failed can run again, without a word", async ({ page, server }) => {
  const plan = heldPlan(server, {
    because: { kind: "check_failed", why: "The Checker took too long." },
  } as Partial<Plan>);
  await page.goto(`/#/plans/${plan.id}`);
  await expect(hold(page)).toContainText("nobody knows whether this step is right");
  await expect(hold(page)).toContainText("The Checker took too long.");
  await hold(page).getByRole("button", { name: "Check again" }).click();
  await send(page, "Check again");
  await expect(steps(page).nth(1)).toContainText("Being checked");
  await expect(hold(page)).toHaveCount(0);
});

test("a change to the plan is shown beside what it replaces, and needs a reason to refuse", async ({
  page,
  server,
}) => {
  const plan = heldPlan(server, {
    because: {
      kind: "change_asked",
      change: {
        reason: "There is no queue here.",
        goals: ["The board shows what is open"],
        criteria: null,
        later_steps: [],
      },
    },
  } as Partial<Plan>);
  await page.goto(`/#/plans/${plan.id}`);
  await expect(hold(page)).toContainText("There is no queue here.");
  await expect(hold(page)).toContainText("The board shows what comes next");
  await expect(hold(page)).toContainText("The board shows what is open");
  await expect(hold(page)).not.toContainText("criteria for this step");
  await hold(page).getByRole("button", { name: "Refuse" }).click();
  await send(page, "Refuse");
  await expect(page.getByRole("dialog")).toBeVisible();
  expect(server.calls).not.toContain(`POST /api/v1/plans/${plan.id}/act`);
  await page.getByRole("textbox", { name: "What to tell the Operator" }).fill("There is one.");
  await send(page, "Refuse");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(hold(page)).toHaveCount(0);
});

test("a stopped plan shows as stopped, even when the answer to that got lost", async ({
  page,
  server,
}) => {
  const plan = heldPlan(server, { stage: "working" });
  await page.goto(`/#/plans/${plan.id}`);
  await page.getByRole("button", { name: "Stop this plan" }).click();
  await page.getByRole("textbox", { name: "What to tell the Operator" }).fill("Not needed.");
  server.loseNextAnswer = true;
  await send(page, "Stop this plan");
  await expect(page.getByText("Not needed.", { exact: true }).last()).toBeVisible();
  await expect(steps(page).nth(1)).toContainText("Not done");
  await expect(page.getByRole("button", { name: "Stop this plan" })).toHaveCount(0);
});

test("long words in a plan are no wider than its screen", async ({ page, server }) => {
  const long = "long".repeat(80);
  const plan = heldPlan(server, {
    goals: [long],
    steps: [step(long, { items: [{ ...BUG, text: long, answer: `    ${"code ".repeat(60)}` }] })],
  });
  await page.goto(`/#/plans/${plan.id}`);
  await expect(hold(page)).toBeVisible();
  const wide = await page.evaluate(() =>
    [...document.querySelectorAll(".page, .page-body, .plan, .hold, .step")]
      .filter((part) => part.scrollWidth > part.clientWidth + 1)
      .map((part) => part.className),
  );
  expect(wide).toEqual([]);
});
