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
const SKIPPER = people[3] as Person;

test("the command for a terminal survives a shell", () => {
  const dockmaster = people[2] as AgentPerson;
  const at = (place: string) => terminalCommand({ person: dockmaster, place });
  expect(at("/work/repo")).toBe("cd /work/repo && boathouse open");
  expect(at("/work/it's $HOME")).toBe("cd '/work/it'\\''s $HOME' && boathouse open");
  const skipper = SKIPPER as AgentPerson;
  expect(terminalCommand({ person: skipper, place: "/work" })).toBe("boathouse open kestrel");
  if (skipper.kind !== "skipper") throw new Error("not a skipper");
  const boat = { ...skipper.boat, name: "-x" };
  expect(terminalCommand({ person: { ...skipper, boat }, place: "/work" })).toBe(
    "boathouse open '-x'",
  );
});

test("general comes first in its category, whatever the other channels are called", () => {
  const held = {
    place: "/work/repo",
    unread: 0,
    unanswered: 0,
    read_through: 0,
    last_post_at: null,
  };
  const channel = (id: number, name: string): Conversation => ({
    ...held,
    id,
    kind: "channel",
    name,
    archived_at: null,
  });
  const direct: Conversation = { ...held, id: 4, kind: "direct", agent: SKIPPER };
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
  expect(people.map(personName)).toEqual(["You", "Boathouse", "Dockmaster", "kestrel"]);
  for (const one of people) {
    expect(people.filter((other) => samePerson(one, other))).toEqual([one]);
  }
});

test("the end of a turn is not the end of the work, and an agent says what it wants", () => {
  const agent = (state: AgentState, holds: Agent["holds"] = []): Agent => ({
    person: SKIPPER,
    place: "/a",
    conversation_id: 1,
    since: null,
    holds,
    copy: null,
    created_at: 0,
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

test("an assignment names who held the ticket: a skipper by its boat, others by themselves", () => {
  expect(people.map(seenHolder)).toEqual([
    { kind: "human" },
    null,
    { kind: "dockmaster", agent_id: (people[2] as { agent_id: string }).agent_id },
    { kind: "skipper", boat_id: (SKIPPER as { boat: { id: string } }).boat.id },
  ]);
  expect(seenHolder(null)).toBeNull();
});

test("agents are told where they can read: a skipper in tickets only, and in its own place", () => {
  const line = (id: number, place: string, agent: Person): Conversation => ({
    id,
    place,
    kind: "direct",
    agent,
    unread: 0,
    unanswered: 0,
    read_through: 0,
    last_post_at: null,
  });
  const dockmaster = people[2] as Person;
  const all = [line(1, "/a", dockmaster), line(2, "/a", SKIPPER), line(3, "/b", SKIPPER)];
  expect(agentsToMention(all, "/a", "ticket")).toEqual([dockmaster, SKIPPER]);
  expect(agentsToMention(all, "/a", "channel")).toEqual([dockmaster]);
  expect(agentsToMention(all, "/b", "channel")).toEqual([]);
});

test.each<[TicketState, Person | null, string[]]>([
  ["new", null, ["promote", "close"]],
  ["ready", null, ["claim", "rerank", "close"]],
  ["claimed", HUMAN, ["finish", "block", "release", "close"]],
  ["blocked", HUMAN, ["finish", "claim", "release", "close"]],
  ["claimed", SKIPPER, ["close"]],
  ["blocked", SKIPPER, ["close"]],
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
  const id = (SKIPPER as { agent_id: `ag_${string}` }).agent_id;
  const boat = (SKIPPER as { boat: Ticket["assigned_to"] }).boat;
  const free = { holder: null, done_by: null, assigned_to: null };
  expect(isWith(free, id, SKIPPER)).toBe(false);
  expect(isWith({ ...free, holder: HUMAN }, id, SKIPPER)).toBe(false);
  expect(isWith({ ...free, holder: SKIPPER }, id)).toBe(true);
  expect(isWith({ ...free, done_by: SKIPPER }, id)).toBe(true);
  expect(isWith({ ...free, assigned_to: boat }, id, SKIPPER)).toBe(true);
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
