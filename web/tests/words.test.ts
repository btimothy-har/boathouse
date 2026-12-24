import { expect, test } from "vitest";
import type { Agent, AgentState, Conversation, Person, TicketState } from "../src/wire";
import {
  agentLine,
  agentOffers,
  agentState,
  agentsToMention,
  dayName,
  offersFor,
  personName,
  readLabels,
  readNumbers,
  samePerson,
  seenHolder,
} from "../src/words";
import { people } from "./wire/examples";

const HUMAN: Person = { kind: "human" };
const SKIPPER = people[3] as Person;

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
