import { expect, test } from "vitest";
import { itemsOf, withMore } from "../src/transcript";
import type { TranscriptEntry } from "../src/wire";

const said = (text: string): TranscriptEntry => ({ kind: "said", at: null, text });
const called = (call: string): TranscriptEntry => ({
  kind: "called",
  at: 1,
  call,
  tool: "shell",
  arguments: {},
});
const returned = (call: string, text: string): TranscriptEntry => ({
  kind: "returned",
  at: 2,
  call,
  text,
  failed: false,
});

test("entries are added, and a fresh answer replaces them", () => {
  const held = [said("one")];
  expect(withMore(held, { entries: [], next: "1", fresh: false })).toBe(held);
  const two = withMore(held, { entries: [said("two")], next: "2", fresh: false });
  expect(two).toEqual([said("one"), said("two")]);
  expect(withMore(two, { entries: [], next: "0", fresh: true })).toEqual([]);
});

test("an answer goes to its call, however late and in whatever order", () => {
  const items = itemsOf([
    called("a"),
    called("b"),
    said("meanwhile"),
    returned("b", "B"),
    returned("a", "A"),
  ]);
  expect(items.map((one) => one.kind)).toEqual(["called", "called", "said"]);
  expect(items.slice(0, 2)).toMatchObject([{ result: { text: "A" } }, { result: { text: "B" } }]);
});

test("a call without an answer waits, and an answer without a call stands alone", () => {
  expect(itemsOf([returned("gone", "x"), called("a")])).toMatchObject([
    { kind: "returned", alone: true },
    { kind: "called", result: null },
  ]);
});
