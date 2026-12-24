import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { Connection, FrameReader } from "../src/data/connection";

const bytes = (text: string) => new TextEncoder().encode(text);

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

test("events come out whole however the bytes are cut", () => {
  const text =
    'event: change\r\nid: 4\r\ndata: {"a":\r\ndata: "é"}\r\n\r\n: still here\n\ndata: x\n\n';
  const expected = [
    { event: "change", data: '{"a":\n"é"}' },
    { event: "message", data: "x" },
  ];
  const all = bytes(text);
  expect(new FrameReader().push(all)).toEqual(expected);
  const reader = new FrameReader();
  expect([...all].flatMap((byte) => reader.push(Uint8Array.of(byte)))).toEqual(expected);
});

function connect(status = 200) {
  const streams: ReadableStreamDefaultController<Uint8Array>[] = [];
  const fetch = vi.fn(async (_path: string, _init: RequestInit) => {
    if (status !== 200) return new Response(null, { status });
    return new Response(new ReadableStream({ start: (stream) => void streams.push(stream) }));
  });
  const heard: string[] = [];
  const connection = new Connection(
    fetch,
    {
      onStatus: (now) => heard.push(now),
      onReset: () => heard.push("reset"),
      onChange: (change) => heard.push(`change ${change.id}`),
    },
    { wait: 100, longestWait: 400, silence: 1000 },
  );
  const say = async (text: string) => {
    streams.at(-1)?.enqueue(bytes(text));
    await vi.advanceTimersByTimeAsync(0);
  };
  return { connection, fetch, heard, streams, say };
}

const READY = 'event: ready\ndata: {"cursor":4}\n\n';

test("is live only once the server says so, and asks to read everything first", async () => {
  const { connection, heard, say } = connect();
  connection.start();
  await vi.advanceTimersByTimeAsync(0);
  expect(heard).toEqual(["connecting"]);
  await say(READY);
  await say('event: change\ndata: {"id":5}\n\n');
  await say("event: something_new\ndata: {}\n\n");
  await say('event: resync\ndata: {"cursor":9}\n\n');
  expect(heard).toEqual(["connecting", "reset", "live", "change 5", "reset", "live"]);
  connection.stop();
});

test("connects again after an end, waiting longer each time, until it is live again", async () => {
  const { connection, fetch, heard, streams, say } = connect();
  connection.start();
  await vi.advanceTimersByTimeAsync(0);
  for (const wait of [100, 200, 400, 400]) {
    streams.at(-1)?.close();
    await vi.advanceTimersByTimeAsync(wait - 1);
    const before = fetch.mock.calls.length;
    await vi.advanceTimersByTimeAsync(1);
    expect(fetch.mock.calls.length).toBe(before + 1);
  }
  await say(READY);
  expect(heard.slice(-2)).toEqual(["reset", "live"]);
  connection.stop();
});

test("a server that says nothing counts as gone, and its comments count as words", async () => {
  const { connection, heard, say } = connect();
  connection.start();
  await vi.advanceTimersByTimeAsync(0);
  await say(READY);
  await vi.advanceTimersByTimeAsync(900);
  await say(": still here\n\n");
  await vi.advanceTimersByTimeAsync(900);
  expect(heard.at(-1)).toBe("live");
  await vi.advanceTimersByTimeAsync(100);
  expect(heard.at(-1)).toBe("lost");
  connection.stop();
});

test("does not come back after a sign-out or a stop", async () => {
  const out = connect(401);
  out.connection.start();
  await vi.advanceTimersByTimeAsync(5000);
  expect(out.heard).toEqual(["connecting", "signed_out"]);
  expect(out.fetch).toHaveBeenCalledOnce();

  const stopped = connect();
  stopped.connection.start();
  await vi.advanceTimersByTimeAsync(0);
  stopped.connection.stop();
  await vi.advanceTimersByTimeAsync(5000);
  expect(stopped.heard).toEqual(["connecting"]);
  expect(stopped.fetch).toHaveBeenCalledOnce();
});
