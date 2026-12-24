import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Connection, FeedListener } from "../src/data/connection";
import { SharedFeed, type TabChannel } from "../src/data/feed";
import type { Change } from "../src/wire";

const TIMES = { hello: 10, beat: 20, gone: 50 };

/** Tabs of one browser. A frozen tab hears nothing, and what it missed is gone. */
class Browser {
  readonly open = new Map<string, TabChannel>();
  readonly frozen = new Set<string>();

  channel(id: string): TabChannel {
    const channel: TabChannel = {
      onmessage: null,
      close: () => this.open.delete(id),
      postMessage: (message) => {
        if (this.frozen.has(id)) return;
        for (const [other, { onmessage }] of [...this.open]) {
          if (other !== id && !this.frozen.has(other)) onmessage?.({ data: message });
        }
      },
    };
    this.open.set(id, channel);
    return channel;
  }

  tab(id: string) {
    const heard: string[] = [];
    let server: FeedListener | null = null;
    const connection = (listener: FeedListener) =>
      ({
        start: () => {
          server = listener;
          listener.onStatus("connecting");
          listener.onReset();
          listener.onStatus("live");
        },
        stop: () => {
          server = null;
        },
        hurry: () => {},
      }) as unknown as Connection;
    const feed = new SharedFeed(
      id,
      {
        onStatus: (status) => heard.push(status),
        onReset: () => heard.push("reset"),
        onChange: (change) => heard.push(`change ${change.id}`),
      },
      { connection, channel: () => this.channel(id) },
      TIMES,
    );
    feed.start();
    return {
      feed,
      heard,
      /** What was heard since the last time this was asked. */
      news: () => heard.splice(0),
      say: (change: number) => server?.onChange({ id: change } as Change),
      lose: () => server?.onStatus("lost"),
    };
  }
}

let browser: Browser;
beforeEach(() => {
  vi.useFakeTimers();
  vi.spyOn(Math, "random").mockReturnValue(0.5);
  browser = new Browser();
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

function pair() {
  const first = browser.tab("a");
  vi.advanceTimersByTime(15);
  const second = browser.tab("b");
  vi.advanceTimersByTime(15);
  return { first, second };
}

test("the first tab leads, and the second hears everything through it", () => {
  const { first, second } = pair();
  expect([first.feed.leads, second.feed.leads]).toEqual([true, false]);
  expect(second.news()).toEqual(["connecting", "reset", "live"]);
  first.say(1);
  first.say(2);
  first.lose();
  expect(second.news()).toEqual(["change 1", "change 2", "lost"]);
});

test("tabs that start together end with one leader", () => {
  const tabs = ["a", "b", "c"].map((id) => browser.tab(id));
  vi.advanceTimersByTime(200);
  expect(tabs.filter((tab) => tab.feed.leads)).toHaveLength(1);
});

test.each(["closes", "freezes"])("another tab takes over when the leader %s", (how) => {
  const { first, second } = pair();
  second.news();
  if (how === "closes") first.feed.stop();
  else browser.frozen.add("a");
  vi.advanceTimersByTime(60);
  expect(second.feed.leads).toBe(true);
  expect(second.news()).toContain("reset");
});

test("a leader that wakes up after it was replaced steps down and reads everything again", () => {
  const { first, second } = pair();
  browser.frozen.add("a");
  vi.advanceTimersByTime(60);
  browser.frozen.delete("a");
  first.news();
  vi.advanceTimersByTime(30);
  expect([first.feed.leads, second.feed.leads]).toEqual([false, true]);
  expect(first.news()).toEqual(["reset"]);
  second.say(7);
  expect(first.news()).toEqual(["change 7"]);
});

test("a tab that slept through a change reads everything again", () => {
  const { first, second } = pair();
  second.news();
  browser.frozen.add("b");
  first.say(1);
  browser.frozen.delete("b");
  first.say(2);
  expect(second.news()).toEqual(["reset"]);

  browser.frozen.add("b");
  first.say(3);
  browser.frozen.delete("b");
  vi.advanceTimersByTime(20);
  expect(second.news()).toEqual(["reset"]);
});

test("a stopped tab hears and says nothing", () => {
  const { first, second } = pair();
  second.feed.stop();
  second.news();
  first.say(1);
  vi.advanceTimersByTime(200);
  expect(second.news()).toEqual([]);
  expect(second.feed.leads).toBe(false);
});

test("without a way to talk, a tab leads itself", () => {
  const start = vi.fn();
  const feed = new SharedFeed(
    "a",
    { onStatus: () => {}, onReset: () => {}, onChange: () => {} },
    { connection: () => ({ start, stop: () => {} }) as unknown as Connection, channel: () => null },
  );
  feed.start();
  expect(start).toHaveBeenCalledOnce();
  feed.stop();
});
