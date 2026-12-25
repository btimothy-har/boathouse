import { expect, test } from "vitest";
import { lines, openPosts, type Timeline, withNewest, withOlder } from "../src/timeline";
import type { Conversation, Person, Post, PostsResponse } from "../src/wire";
import { posts as example } from "./wire/examples";

const HUMAN: Person = { kind: "human" };
const AGENT: Person = { kind: "dockmaster", agent_id: "ag_1", dock_id: "dk_1" };
const NOON = new Date(2030, 0, 2, 12).getTime();
const MINUTE = 60_000;

const post = (id: number, more: Partial<Post> = {}): Post => ({
  id,
  author: HUMAN,
  at: NOON,
  text: `${id}`,
  change: null,
  receipts: [],
  ask: null,
  ...more,
});
const page = (ids: number[], older: boolean): PostsResponse => ({
  ...example,
  posts: ids.map((id) => post(id)),
  older,
});
const ids = (timeline: Timeline) => [timeline.posts.map((one) => one.id), timeline.older];

test("a post is open until somebody answered it", () => {
  const channel: Conversation = {
    id: 1,
    place: "/work/repo",
    kind: "channel",
    name: "general",
    archived_at: null,
    unread: 0,
    unanswered: 2,
    read_through: 0,
    last_post_at: NOON,
  };
  const posts = [
    post(1),
    post(2, { receipts: [{ agent: AGENT, progress: "taken", at: NOON }] }),
    post(3, { receipts: [{ agent: AGENT, progress: "answered", at: NOON, by: 4 }] }),
    post(4, { author: AGENT, ask: { state: "answered", by: 5 } }),
    // Typed at the terminal of whoever asked.
    post(5),
  ];
  expect([...openPosts(channel, posts)]).toEqual([1, 2]);
  expect([...openPosts({ ...channel, unanswered: 0 }, posts)]).toEqual([]);
  const ticket: Conversation = {
    ...channel,
    kind: "ticket",
    number: 1,
    title: "Talk",
    state: "claimed",
  };
  // In a ticket that nobody has, a post waits for nobody.
  expect([...openPosts(ticket, posts)]).toEqual([2]);
});

test("a newer page keeps the older posts that were asked for", () => {
  let held = withNewest(null, page([4, 5, 6], true));
  held = withOlder(held, 4, page([1, 2, 3], false));
  expect(ids(held)).toEqual([[1, 2, 3, 4, 5, 6], false]);
  held = withNewest(held, page([6, 7, 8], true));
  expect(ids(held)).toEqual([[1, 2, 3, 4, 5, 6, 7, 8], false]);
});

test("when more was written than a page holds, the timeline starts afresh instead of hiding a gap", () => {
  const held = withNewest(withNewest(null, page([1, 2, 3], false)), page([7, 8, 9], true));
  expect(ids(held)).toEqual([[7, 8, 9], true]);
  // An older page that was on its way belongs to the timeline from before.
  expect(withOlder(held, 1, page([0], false))).toBe(held);
});

test("an empty conversation fills up", () => {
  const held = withNewest(null, page([], false));
  expect(ids(withNewest(held, page([3], false)))).toEqual([[3], false]);
});

test("the line for new posts stands before the first unread one by somebody else", () => {
  const all = [post(1), post(2), post(3, { author: AGENT }), post(4, { author: AGENT })];
  const starting = (read: number) =>
    lines(all, read)
      .filter((line) => line.startsNew)
      .map((line) => line.post.id);
  expect([starting(0), starting(3), starting(4)]).toEqual([[3], [4], []]);
});

test("posts stand under one name only when they follow closely and nothing comes between", () => {
  const joins = (before: Partial<Post>, after: Partial<Post>) =>
    lines([post(1, before), post(2, after)], 9)[1]?.joins;
  expect(joins({}, { at: NOON + MINUTE })).toBe(true);
  expect(joins({}, { at: NOON + 6 * MINUTE })).toBe(false);
  expect(joins({}, { author: AGENT })).toBe(false);
  expect(joins({ change: "claim" }, {})).toBe(false);
  expect(joins({ at: NOON - 12 * 60 * MINUTE - 1 }, { at: NOON - 12 * 60 * MINUTE })).toBe(false);
});
