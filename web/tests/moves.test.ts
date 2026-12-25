import { expect, test } from "vitest";
import { dropOn, rankAt } from "../src/moves";
import type { Person, Ticket, TicketState } from "../src/wire";

const queued = (number: number, rank: number | null, worksite = "/a") => ({
  worksite,
  number,
  rank,
});

test("a drop in the queue lands where the line showed it", () => {
  const queue = [queued(1, 1), queued(2, 2), queued(3, 3)];
  const [first, second, third] = queue as [(typeof queue)[0], (typeof queue)[0], (typeof queue)[0]];
  expect(rankAt(first, queue, 3)).toBe(3);
  expect(rankAt(first, queue, 2)).toBe(2);
  expect(rankAt(third, queue, 0)).toBe(1);
  expect(rankAt(third, queue, 1)).toBe(2);
  // On either side of itself it stays.
  expect(rankAt(second, queue, 1)).toBe(2);
  expect(rankAt(second, queue, 2)).toBe(2);
  // One from another column.
  expect(rankAt(queued(9, null), queue, 0)).toBe(1);
  expect(rankAt(queued(9, null), queue, 3)).toBe(4);
  expect(rankAt(queued(9, null), [], 0)).toBe(1);
});

test("a drop counts only its own worksite, and tickets that a filter hides keep theirs", () => {
  const mixed = [queued(1, 1), queued(1, 1, "/b"), queued(2, 4)];
  expect(rankAt(queued(9, null), mixed, 2)).toBe(2);
  expect(rankAt(queued(9, null), mixed, 3)).toBe(5);
  expect(rankAt(queued(9, null, "/b"), mixed, 3)).toBe(2);
});

test("a drop is a named action, asks for words where they are needed, or is refused", () => {
  const human: Person = { kind: "human" };
  const agent: Person = { kind: "foreman", agent_id: "ag_1", floor_id: "fl_1" };
  const at = (state: TicketState, holder: Person | null = null) => ({ state, holder }) as Ticket;
  const asks = (action: string) => ({ ask: expect.objectContaining({ action }) });

  expect(dropOn(at("new"), "ready", 2)).toEqual({ act: { action: "promote", rank: 2 } });
  expect(dropOn(at("ready"), "ready", 2)).toEqual({ act: { action: "rerank", rank: 2 } });
  expect(dropOn(at("done"), "ready", 1)).toEqual({ act: { action: "return", rank: 1 } });
  expect(dropOn(at("ready"), "claimed", 1)).toEqual({ act: { action: "claim" } });
  expect(dropOn(at("claimed", human), "done", 1)).toEqual(asks("finish"));
  expect(dropOn(at("claimed", human), "blocked", 1)).toEqual(asks("block"));
  expect(dropOn(at("new"), "closed", 1)).toEqual(asks("close"));

  expect(dropOn(at("new"), "done", 1)).toBeNull();
  expect(dropOn(at("ready"), "new", 1)).toBeNull();
  expect(dropOn(at("claimed", agent), "ready", 1)).toBeNull();
  expect(dropOn(at("claimed", agent), "claimed", 1)).toBeNull();
});
