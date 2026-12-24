import type { Change } from "../wire";

/** `signed_out` is the end: connecting again would only be refused again. */
export type FeedStatus = "connecting" | "live" | "lost" | "signed_out";

export interface FeedListener {
  onStatus: (status: FeedStatus) => void;
  /** Changes may have been missed, so everything has to be read again. Always comes first. */
  onReset: () => void;
  onChange: (change: Change) => void;
}

export interface Frame {
  event: string;
  data: string;
}

/** Takes a stream of server-sent events apart. Bytes may be cut anywhere. */
export class FrameReader {
  private readonly decoder = new TextDecoder();
  private rest = "";

  push(bytes: Uint8Array): Frame[] {
    this.rest += this.decoder.decode(bytes, { stream: true });
    const frames: Frame[] = [];
    for (;;) {
      const end = /\r?\n\r?\n/.exec(this.rest);
      if (!end) return frames;
      const lines = this.rest.slice(0, end.index).split(/\r?\n/);
      this.rest = this.rest.slice(end.index + end[0].length);
      const field = (name: string) =>
        lines
          .filter((line) => line.startsWith(`${name}:`))
          .map((line) => line.slice(name.length + 1).replace(/^ /, ""));
      const data = field("data").join("\n");
      if (data) frames.push({ event: field("event").at(-1) ?? "message", data });
    }
  }
}

export interface ConnectionTimes {
  /** The first wait before connecting again. It doubles up to `longestWait`. */
  wait: number;
  longestWait: number;
  /** The server says something every 15 seconds. After this long without a word, the connection is dead. */
  silence: number;
}

const TIMES: ConnectionTimes = { wait: 500, longestWait: 8000, silence: 40_000 };

/**
 * One connection to the live feed, made again whenever it ends. It asks for no missed changes: every new connection
 * tells its listener to read everything again, which is right whatever happened in between.
 */
export class Connection {
  private abort: AbortController | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private failures = 0;

  constructor(
    private readonly fetch: (path: string, init: RequestInit) => Promise<Response>,
    private readonly listener: FeedListener,
    private readonly times: ConnectionTimes = TIMES,
  ) {}

  start(): void {
    this.listener.onStatus("connecting");
    void this.connect();
  }

  stop(): void {
    clearTimeout(this.timer);
    this.abort?.abort();
    this.abort = null;
  }

  /** Connects at once instead of waiting for the next try. */
  hurry(): void {
    if (this.abort) return;
    clearTimeout(this.timer);
    void this.connect();
  }

  private async connect(): Promise<void> {
    const abort = new AbortController();
    this.abort = abort;
    // Whatever ends this attempt, only the first end counts, and none after `stop`.
    const lost = () => {
      if (this.abort !== abort) return;
      this.stop();
      this.listener.onStatus("lost");
      const wait = Math.min(this.times.wait * 2 ** this.failures, this.times.longestWait);
      this.failures += 1;
      this.timer = setTimeout(() => void this.connect(), wait);
    };
    const listen = () => {
      clearTimeout(this.timer);
      this.timer = setTimeout(lost, this.times.silence);
    };

    listen();
    try {
      const response = await this.fetch("/api/v1/changes", {
        headers: { Accept: "text/event-stream" },
        signal: abort.signal,
      });
      if (this.abort !== abort) return;
      if (response.status === 401) {
        this.stop();
        this.listener.onStatus("signed_out");
        return;
      }
      if (!response.ok || !response.body) return lost();
      const reader = response.body.getReader();
      const frames = new FrameReader();
      for (;;) {
        const { done, value } = await reader.read();
        if (this.abort !== abort) return;
        if (done) return lost();
        listen();
        for (const frame of frames.push(value)) this.take(frame);
      }
    } catch {
      lost();
    }
  }

  private take({ event, data }: Frame): void {
    if (event === "ready" || event === "resync") {
      this.failures = 0;
      this.listener.onReset();
      this.listener.onStatus("live");
    } else if (event === "change") {
      this.listener.onChange(JSON.parse(data) as Change);
    }
  }
}
