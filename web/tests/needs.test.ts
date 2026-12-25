import { expect, test } from "vitest";
import { needsOf } from "../src/needs";
import type { Person, WaitingResponse } from "../src/wire";

const FOREMAN: Person = { kind: "foreman", agent_id: "ag_1", floor_id: "fl_1" };

test("each channel counts the questions that are open in it", () => {
  const ask = (id: number, post: number) => ({
    conversation: { id, kind: "channel", place: "/a" },
    post: { id: post, author: FOREMAN, text: "May I?" },
  });
  const asks = [ask(1, 1), ask(2, 2), ask(2, 3)];
  const needs = needsOf({ asks, plans: [], agents: [] } as unknown as WaitingResponse);
  expect([...needs.channels]).toEqual([
    [1, 1],
    [2, 2],
  ]);
});

test("an agent counts as stuck when its state says it cannot go on", () => {
  const agent = (id: string, state: string) => ({ person: { ...FOREMAN, agent_id: id }, state });
  const agents = [agent("ag_1", "blocked"), agent("ag_2", "failed"), agent("ag_3", "done")];
  const needs = needsOf({ asks: [], plans: [], agents } as unknown as WaitingResponse);
  expect([...needs.stuck]).toEqual(["ag_1", "ag_2"]);
});
