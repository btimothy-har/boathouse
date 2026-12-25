import { expect, test } from "vitest";
import { askedBy, needsOf } from "../src/needs";
import type { Person, WaitingResponse } from "../src/wire";

const FOREMAN: Person = { kind: "foreman", agent_id: "ag_1", floor_id: "fl_1" };

test("a question in a channel is on the channel, and any other is on the page of whoever asked", () => {
  const ask = (id: number, kind: string, post: number) => ({
    conversation: { id, kind, place: "/a", agent: FOREMAN },
    post: { id: post, author: FOREMAN, text: "May I?" },
  });
  const waiting = {
    asks: [ask(1, "channel", 1), ask(2, "ticket", 2), ask(2, "ticket", 3), ask(3, "direct", 4)],
    plans: [],
    agents: [],
  } as unknown as WaitingResponse;

  const needs = needsOf(waiting);
  expect([...needs.channels]).toEqual([[1, 1]]);
  // Nothing that is not in a channel is left out of what the agent's page shows.
  const shown = askedBy("ag_1", waiting).map((asks) => asks.map((one) => one.post.id));
  expect(shown).toEqual([[2, 3], [4]]);
  expect(askedBy("ag_2", waiting)).toEqual([]);
});

test("an agent counts as stuck when its state says it cannot go on", () => {
  const agent = (id: string, state: string) => ({ person: { ...FOREMAN, agent_id: id }, state });
  const agents = [agent("ag_1", "blocked"), agent("ag_2", "failed"), agent("ag_3", "done")];
  const needs = needsOf({ asks: [], plans: [], agents } as unknown as WaitingResponse);
  expect([...needs.stuck]).toEqual(["ag_1", "ag_2"]);
});
