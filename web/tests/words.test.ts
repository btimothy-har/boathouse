import { expect, test } from "vitest";
import type { Person, TicketState } from "../src/wire";
import { dayName, offersFor, personName, readLabels, readNumbers, samePerson } from "../src/words";
import { people } from "./wire/examples";

const HUMAN: Person = { kind: "human" };
const SKIPPER = people[3] as Person;

test("everybody has a name, and is only the same as themselves", () => {
  expect(people.map(personName)).toEqual(["You", "Boathouse", "Dockmaster", "kestrel"]);
  for (const one of people) {
    expect(people.filter((other) => samePerson(one, other))).toEqual([one]);
  }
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
