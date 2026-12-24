import { expect, test, vi } from "vitest";
import { ApiError, createApi, createRequest, queries, withQuery } from "../src/data/api";
import type { Ask, PostsResponse } from "../src/wire";
import { changes, people, posts, refused, ticketDetail } from "./wire/examples";

const answering = (body: BodyInit | null, init: ResponseInit) => {
  const signedOut = vi.fn();
  const fetch = vi.fn(async (_path: string, _init?: RequestInit) => new Response(body, init));
  return { request: createRequest(fetch, signedOut), fetch, signedOut };
};

test("a place goes in the query, encoded", () => {
  expect(queries.ticket("/work/a b&c", 4).path).toBe("/api/v1/tickets/4?place=%2Fwork%2Fa+b%26c");
  expect(withQuery("/x", { place: null, label: undefined })).toBe("/x");
});

test("a refusal comes with the server's own words", async () => {
  const { request, signedOut } = answering(JSON.stringify(refused), { status: 409 });
  await expect(request("GET", "/x")).rejects.toEqual(new ApiError("conflict", refused.message));
  expect(signedOut).not.toHaveBeenCalled();
});

test("an ended sign-in is told apart from every other refusal", async () => {
  const body = JSON.stringify({ error: "unauthorized", message: "sign in first" });
  const { request, signedOut } = answering(body, { status: 401 });
  await expect(request("GET", "/x")).rejects.toMatchObject({ kind: "unauthorized" });
  expect(signedOut).toHaveBeenCalledOnce();
});

test.each([
  ["<html>bad gateway</html>", 502],
  ['{"tickets": [', 200],
])("an answer that is not Boathouse's counts as no answer: %s", async (body, status) => {
  await expect(answering(body, { status }).request("GET", "/x")).rejects.toMatchObject({
    kind: "unreachable",
  });
});

test("a write sends JSON, and one without a body says nothing about it", async () => {
  const { request, fetch } = answering(null, { status: 204 });
  const api = createApi(request);
  await api.markRead(9, 21);
  await api.withdraw("/work/repo", 4);
  expect(fetch.mock.calls).toEqual([
    [
      "/api/v1/conversations/9/read",
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: '{"through":21}',
      },
    ],
    ["/api/v1/tickets/4/withdraw?place=%2Fwork%2Frepo", { method: "POST" }],
  ]);
});

test("each change is read again by the answers it can alter", () => {
  const touching = <T>(
    query: { touchedBy: (c: (typeof changes)[number], held: T) => boolean },
    held: T,
  ) => changes.filter((change) => query.touchedBy(change, held)).map((change) => change.id);
  // The posts in the examples are those of ticket 4, conversation 9.
  expect(touching(queries.posts(9), { ...posts, posts: [] })).toEqual([41, 42, 43, 44, 45, 49, 52]);
  expect(touching(queries.ticket("/work/repo", 7), ticketDetail)).toEqual([41, 42, 43, 44, 45]);
  expect(touching(queries.ticket("/work/other", 7), ticketDetail)).toEqual([]);
  const agents = changes.filter((one) => one.type === "agent_changed").map((one) => one.id);
  expect(agents.length).toBeGreaterThan(0);
  const tickets = touching(queries.ticket("/work/repo", 7), ticketDetail);
  const all = touching(queries.agents({ place: null }), { agents: [] });
  expect(all).toEqual([...tickets, ...agents].sort());
  expect(touching(queries.agents({ place: "/work/other" }), { agents: [] })).toEqual([]);
  // An agent that is closed withdraws what it asked, so a conversation with an open ask follows its agent.
  const [asked] = posts.posts.filter((post) => (post.ask as Ask | null)?.state === "open");
  const asker = (id: string) =>
    ({ ...posts, posts: [{ ...asked, author: { ...people[3], agent_id: id } }] }) as PostsResponse;
  const [moved] = changes.filter((one) => one.type === "agent_changed");
  expect(touching(queries.posts(9), asker(moved?.agent_id ?? ""))).toContain(moved?.id);
  expect(touching(queries.posts(9), asker("ag_other"))).not.toContain(moved?.id);
  const calls = touching(queries.waiting(), { asks: [], plans: [], agents: [] });
  const plans = changes.filter((one) => one.type === "plan_changed").map((one) => one.id);
  expect(plans.length).toBeGreaterThan(0);
  expect(calls).toEqual(expect.arrayContaining([...tickets, ...agents, ...plans]));
  expect(touching(queries.places(), { places: [] })).toEqual([41, 42, 44, 45, 47, 48, 49, 50, 51]);
});
