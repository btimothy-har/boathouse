import { useCallback, useLayoutEffect, useState } from "preact/hooks";
import { newKey } from "../drafts";
import type { AgentId, PlaceKey } from "../wire";
import { createApi, createRequest, type Query } from "./api";
import { Cache, type Held } from "./cache";
import { Connection, type FeedStatus } from "./connection";
import { SharedFeed, type TabChannel } from "./feed";

export { ApiError, isUnreachable, queries } from "./api";
export type { FeedStatus } from "./connection";

/** A value that components can follow. */
class Followed<T> {
  private readonly listeners = new Set<() => void>();
  constructor(private value: T) {}

  get = (): T => this.value;

  set = (value: T): void => {
    if (value === this.value) return;
    this.value = value;
    for (const listener of [...this.listeners]) listener();
  };

  follow = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };
}

function useFollowed<T>(followed: Followed<T>): T {
  const [value, setValue] = useState(followed.get);
  useLayoutEffect(() => {
    const read = () => setValue(followed.get);
    read();
    return followed.follow(read);
  }, [followed]);
  return value;
}

/** `unknown` until the server has said who this is. */
export type SignIn = "unknown" | "in" | "out";

const signIn = new Followed<SignIn>("unknown");
const feedStatus = new Followed<FeedStatus>("connecting");

const request = createRequest(
  (path, init) => fetch(path, init),
  () => signIn.set("out"),
);
export const api = createApi(request);
export const cache = new Cache((path) => request("GET", path));

const feed = new SharedFeed(
  newKey(),
  {
    onStatus: (status) => {
      feedStatus.set(status);
      if (status === "signed_out") signIn.set("out");
    },
    onReset: () => cache.reset(),
    onChange: (change) => cache.changed(change),
  },
  {
    connection: (listener) => new Connection((path, init) => fetch(path, init), listener),
    channel: () =>
      typeof BroadcastChannel === "function"
        ? (new BroadcastChannel("boathouse:feed") as unknown as TabChannel)
        : null,
  },
);

/** Reads again what a write to a ticket altered. The feed says so too, but it may be down. */
export const ticketsMoved = (place: PlaceKey) =>
  cache.changed({ id: 0, at: 0, place, type: "ticket_moved", number: 0, state: "new" });

/** The same for something that was done to an agent. */
export const agentMoved = (place: PlaceKey, agent_id: AgentId) =>
  cache.changed({ id: 0, at: 0, place, type: "agent_changed", agent_id });

/** The same for an answer to a Float plan. */
export const planMoved = (place: PlaceKey, plan_id: number) =>
  cache.changed({ id: 0, at: 0, place, type: "plan_changed", plan_id });

export const useSignIn = () => useFollowed(signIn);
export const useFeedStatus = () => useFollowed(feedStatus);

/** Asks the server whether this browser is signed in. Rejects when the server does not answer. */
export async function checkSignIn(): Promise<void> {
  try {
    await request("GET", "/api/v1/me");
    signIn.set("in");
  } catch (error) {
    if (signIn.get() !== "out") throw error;
  }
}

export async function signOut(): Promise<void> {
  await api.signOut();
  signIn.set("out");
}

/** Follows the server for as long as the caller is on the page. */
export function useFeed(): void {
  useLayoutEffect(() => {
    const hurry = () => {
      if (document.visibilityState === "visible") feed.hurry();
    };
    const stop = () => feed.stop();
    // A page that comes back from the browser's cache was stopped when it was left.
    const comeBack = (event: PageTransitionEvent) => {
      if (event.persisted) feed.start();
    };
    feed.start();
    document.addEventListener("visibilitychange", hurry);
    window.addEventListener("online", hurry);
    window.addEventListener("pagehide", stop);
    window.addEventListener("pageshow", comeBack);
    return () => {
      document.removeEventListener("visibilitychange", hurry);
      window.removeEventListener("online", hurry);
      window.removeEventListener("pagehide", stop);
      window.removeEventListener("pageshow", comeBack);
      feed.stop();
      cache.clear();
    };
  }, []);
}

export interface Answer<T> extends Held<T> {
  retry: () => void;
}

/** What the server says, kept up to date. `null` asks nothing. */
export function useQuery<T>(query: Query<T> | null): Answer<T> {
  const [, redraw] = useState({});
  const path = query?.path ?? null;
  // biome-ignore lint/correctness/useExhaustiveDependencies: a query is new on each draw, and its path says which it is
  useLayoutEffect(() => (query ? cache.watch(query, () => redraw({})) : undefined), [path]);
  const retry = useCallback(() => {
    if (path) cache.again(path);
  }, [path]);
  return { ...(query ? cache.held(query) : { data: undefined, error: null }), retry };
}
