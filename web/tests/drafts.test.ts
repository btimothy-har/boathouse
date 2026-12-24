import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { loadDraft, newKey, saveDraft } from "../src/drafts";

let stored: Map<string, string>;

beforeEach(() => {
  stored = new Map();
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => stored.get(key) ?? null,
    setItem: (key: string, value: string) => stored.set(key, value),
    removeItem: (key: string) => stored.delete(key),
  });
});
afterEach(() => vi.unstubAllGlobals());

test("a draft comes back with its key, and an empty one leaves nothing", () => {
  saveDraft("conversation:1", { text: "hello", key: "k1" });
  expect(loadDraft("conversation:1")).toEqual({ text: "hello", key: "k1" });
  expect(loadDraft("conversation:2")).toEqual({ text: "" });
  saveDraft("conversation:1", { text: "" });
  expect(stored.size).toBe(0);
});

test("the agents to tell are kept, even before a word is written", () => {
  saveDraft("x", { text: "", mentions: ["ag_1"] });
  expect(loadDraft("x")).toEqual({ text: "", mentions: ["ag_1"] });
  saveDraft("x", { text: "", mentions: [] });
  expect(stored.size).toBe(0);
});

test.each(["", "null", "7", "{", '{"text":7}'])(
  "what cannot be read counts as empty: %s",
  (value) => {
    stored.set("boathouse:draft:x", value);
    expect(loadDraft("x")).toEqual({ text: "" });
  },
);

test("a browser that refuses storage does not stop anybody from typing", () => {
  vi.stubGlobal("localStorage", {
    getItem() {
      throw new Error("refused");
    },
    setItem() {
      throw new Error("full");
    },
  });
  saveDraft("x", { text: "hello" });
  expect(loadDraft("x")).toEqual({ text: "" });
});

test("keys fit what the API takes and differ", () => {
  expect(newKey()).toMatch(/^[A-Za-z0-9_-]{1,64}$/);
  expect(newKey()).not.toBe(newKey());
});
