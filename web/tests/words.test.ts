import { expect, test } from "vitest";
import type {
  Agent,
  AgentState,
  Conversation,
  HoldReason,
  Person,
  Plan,
  Ticket,
  TicketState,
} from "../src/wire";
import {
  type AgentPerson,
  agentLine,
  agentOffers,
  agentState,
  agentsToMention,
  dayName,
  holdOffers,
  inCategory,
  isWith,
  offersFor,
  personName,
  readLabels,
  readNumbers,
  samePerson,
  seenHolder,
  stepStanding,
  stepState,
  terminalCommand,
  unreadIn,
} from "../src/words";
import { people, plans } from "./wire/examples";

const HUMAN: Person = { kind: "human" };
const OPERATOR = people[3] as Person;

test("the command for a terminal survives a shell", () => {
  const foreman = people[2] as AgentPerson;
  const at = (place: string) => terminalCommand({ person: foreman, place });
  expect(at("/work/repo")).toBe("cd /work/repo && hopper open");
  expect(at("/work/it's $HOME")).toBe("cd '/work/it'\\''s $HOME' && hopper open");
  const operator = OPERATOR as AgentPerson;
  expect(terminalCommand({ person: operator, place: "/work" })).toBe("hopper open kestrel");
  if (operator.kind !== "operator") throw new Error("not an operator");
  const job = { ...operator.job, name: "-x" };
  expect(terminalCommand({ person: { ...operator, job }, place: "/work" })).toBe(
    "hopper open '-x'",
  );
});

test("general comes first in its category, whatever the other channels are called", () => {
  const held = {
    place: "/work/repo",
    unread: 0,
    unanswered: 0,
    read_through: 0,
  };
  const channel = (id: number, name: string): Conversation => ({
    ...held,
    id,
    kind: "channel",
    name,
    archived_at: null,
  });
  const direct: Conversation = { ...held, id: 4, kind: "direct", agent: OPERATOR };
  const parts = inCategory([channel(1, "alpha"), direct, channel(2, "general"), channel(3, "web")]);
  expect(parts.channels.map((one) => one.id)).toEqual([2, 1, 3]);
  expect(parts.tickets).toEqual([]);
  expect(
    unreadIn([
      { ...channel(1, "alpha"), unread: 2 },
      { ...direct, unread: 5 },
    ]),
  ).toBe(2);
});

test("everybody has a name, and is only the same as themselves", () => {
  expect(people.map(personName)).toEqual(["You", "Hopper", "Foreman", "kestrel"]);
  for (const one of people) {
    expect(people.filter((other) => samePerson(one, other))).toEqual([one]);
  }
});

test("the end of a turn is not the end of the work, and an agent says what it wants", () => {
  const agent = (state: AgentState, holds: Agent["holds"] = []): Agent => ({
    person: OPERATOR,
    place: "/a",
    conversation_id: 1,
    since: null,
    holds,
    copy: null,
    level: null,
    ...state,
  });
  const held: Agent["holds"] = [{ number: 1, title: "x", state: "claimed", closed_as: null }];
  expect(agentState(agent({ state: "done" }))).toBe("Turn ended");
  expect(agentState(agent({ state: "done" }, held))).toBe("Stopped with open work");
  expect(agentState(agent({ state: "ended", why: "" }, held))).toBe("Ended with open work");
  expect(agentState(agent({ state: "working" }, held))).toBe("Working");
  const blocked = agent({ state: "blocked", on: "permission", line: "Run make?" });
  expect(agentLine(blocked)).toBe("It asks for permission at its terminal. Run make?");
  expect(agentOffers({ state: "idle" })).toEqual(["restart", "close"]);
  expect(agentOffers({ state: "closed" })).toEqual([]);
});

test("an assignment names who held the ticket: an operator by its job, others by themselves", () => {
  expect(people.map(seenHolder)).toEqual([
    { kind: "human" },
    null,
    { kind: "foreman", agent_id: (people[2] as { agent_id: string }).agent_id },
    { kind: "operator", job_id: (OPERATOR as { job: { id: string } }).job.id },
  ]);
  expect(seenHolder(null)).toBeNull();
});

test("a post in a ticket can name the agents of its own place", () => {
  const line = (id: number, place: string, agent: Person): Conversation => ({
    id,
    place,
    kind: "direct",
    agent,
    unread: 0,
    unanswered: 0,
    read_through: 0,
  });
  const foreman = people[2] as Person;
  const all = [line(1, "/a", foreman), line(2, "/a", OPERATOR), line(3, "/b", OPERATOR)];
  expect(agentsToMention(all, "/a")).toEqual([foreman, OPERATOR]);
  expect(agentsToMention(all, "/b")).toEqual([OPERATOR]);
  expect(agentsToMention(all, "/c")).toEqual([]);
});

test.each<[TicketState, Person | null, string[]]>([
  ["new", null, ["promote", "close"]],
  ["ready", null, ["claim", "rerank", "close"]],
  ["claimed", HUMAN, ["finish", "block", "release", "close"]],
  ["blocked", HUMAN, ["finish", "claim", "release", "close"]],
  ["claimed", OPERATOR, ["close"]],
  ["blocked", OPERATOR, ["close"]],
  ["done", null, ["close", "return"]],
  ["closed", null, []],
])("what the person can do with a %s ticket", (state, holder, actions) => {
  expect(offersFor({ state, holder }).map((offer) => offer.action)).toEqual(actions);
});

test.each<[HoldReason["kind"], string[]]>([
  ["declined", ["approve", "refuse with words"]],
  ["not_settled", ["continue with words", "approve"]],
  ["check_failed", ["continue", "approve"]],
  ["change_asked", ["approve", "refuse with words"]],
])("a plan held as %s has its own answers", (kind, answers) => {
  const offers = holdOffers({ kind });
  expect(offers.map((one) => one.action + (one.needsText ? " with words" : ""))).toEqual(answers);
});

test("only a step that passed its check says so", () => {
  const plan = plans.find((one) => one.stage === "held") as Plan;
  expect(plan.steps.map((_, index) => stepState(plan, index))).toEqual([
    "Done, never checked",
    "Passed its check",
    "Not passed, let through by you",
    "Waits for an answer",
    "Later",
  ]);
  expect(stepStanding(plan, 3)).toBe("open");
  const stopped: Plan = { ...plan, stage: "stopped", why: "" };
  expect(stepState(stopped, 1)).toBe("Passed its check");
  expect(stepState(stopped, 3)).toBe("Not done");
  expect(stepState(stopped, 4)).toBe("Not done");
});

test("a ticket is with whoever holds it, finished it or has it assigned", () => {
  const id = (OPERATOR as { agent_id: `ag_${string}` }).agent_id;
  const job = (OPERATOR as { job: Ticket["assigned_to"] }).job;
  const free = { holder: null, done_by: null, assigned_to: null };
  expect(isWith(free, id, OPERATOR)).toBe(false);
  expect(isWith({ ...free, holder: HUMAN }, id, OPERATOR)).toBe(false);
  expect(isWith({ ...free, holder: OPERATOR }, id)).toBe(true);
  expect(isWith({ ...free, done_by: OPERATOR }, id)).toBe(true);
  expect(isWith({ ...free, assigned_to: job }, id, OPERATOR)).toBe(true);
});

test("days near today have a name", () => {
  const now = new Date(2030, 0, 2, 0, 30).getTime();
  expect(dayName(now - 29 * 60_000, now)).toBe("Today");
  expect(dayName(now - 31 * 60_000, now)).toBe("Yesterday");
  expect(dayName(new Date(2029, 11, 24, 9).getTime(), now)).toBe("Monday 24 December");
});

test("labels and ticket numbers are read as people type them", () => {
  expect(readLabels(" web, bug  idea,")).toEqual(["web", "bug", "idea"]);
  expect(readNumbers("#5, 7 12")).toEqual([5, 7, 12]);
  expect(readNumbers("")).toEqual([]);
  expect(() => readNumbers("5, five")).toThrow("Write tickets as their numbers");
});
