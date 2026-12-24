import type { Change } from "../wire";
import type { Connection, FeedListener, FeedStatus } from "./connection";

// A browser allows about six connections to one server, and each tab with a live feed of its own would hold one for
// good. So the tabs share one: a tab leads, holds the connection and tells the others what it hears.

/** What the leading tab says. `seq` counts what it told, so a tab that missed something notices. */
interface Told {
  from: string;
  /** Grows with every new leader. When two tabs lead, the higher term stays and the other steps down. */
  term: number;
  seq: number;
}

export type TabMessage =
  | { type: "hello" }
  | ({ type: "state"; status: FeedStatus } & Told)
  | ({ type: "reset" } & Told)
  | ({ type: "change"; change: Change } & Told)
  | { type: "resign"; from: string; term: number };

export interface TabChannel {
  postMessage: (message: TabMessage) => void;
  onmessage: ((event: { data: TabMessage }) => void) | null;
  close: () => void;
}

export interface FeedTimes {
  /** How long a new tab waits for a leader to answer. */
  hello: number;
  beat: number;
  /** After this long without a word from the leader, another tab takes over. */
  gone: number;
}

const TIMES: FeedTimes = { hello: 200, beat: 2000, gone: 5000 };

type Leader = { from: string; term: number };

const outranks = (one: Leader, other: Leader) =>
  one.term !== other.term ? one.term > other.term : one.from > other.from;

export class SharedFeed {
  private channel: TabChannel | null = null;
  private connection: Connection | null = null;
  private leader: Leader | null = null;
  /** The highest term seen, so that a new leader outranks a silent old one that comes back. */
  private term = 0;
  private seq = 0;
  private status: FeedStatus = "connecting";
  private takeover: ReturnType<typeof setTimeout> | undefined;
  private heartbeat: ReturnType<typeof setInterval> | undefined;

  constructor(
    private readonly id: string,
    private readonly listener: FeedListener,
    private readonly open: {
      connection: (listener: FeedListener) => Connection;
      /** `null` when the browser cannot let tabs talk. Then every tab leads itself. */
      channel: () => TabChannel | null;
    },
    private readonly times: FeedTimes = TIMES,
  ) {}

  get leads(): boolean {
    return this.connection !== null;
  }

  start(): void {
    this.setStatus("connecting", true);
    this.channel = this.open.channel();
    if (!this.channel) {
      this.lead();
      return;
    }
    this.channel.onmessage = (event) => this.hear(event.data);
    // Before asking, so that an answer finds the timer it has to move.
    this.expectLeader(this.times.hello);
    this.channel.postMessage({ type: "hello" });
  }

  stop(): void {
    clearTimeout(this.takeover);
    if (this.leads) {
      this.stepDown();
      this.channel?.postMessage({ type: "resign", from: this.id, term: this.term });
    }
    this.leader = null;
    if (this.channel) {
      this.channel.onmessage = null;
      this.channel.close();
      this.channel = null;
    }
  }

  /** The person is looking at this tab again, so do not wait out a pause between two tries. */
  hurry(): void {
    if (this.status === "lost") this.connection?.hurry();
  }

  private setStatus(status: FeedStatus, always = false): void {
    if (this.status === status && !always) return;
    this.status = status;
    this.listener.onStatus(status);
  }

  private expectLeader(within: number): void {
    clearTimeout(this.takeover);
    this.takeover = setTimeout(() => this.lead(), within);
  }

  private told(): Told {
    return { from: this.id, term: this.term, seq: this.seq };
  }

  private lead(): void {
    clearTimeout(this.takeover);
    this.term += 1;
    this.seq = 0;
    this.leader = { from: this.id, term: this.term };
    const beat = () =>
      this.channel?.postMessage({ type: "state", status: this.status, ...this.told() });
    this.connection = this.open.connection({
      onStatus: (status) => {
        this.setStatus(status);
        beat();
      },
      onReset: () => {
        this.seq += 1;
        this.channel?.postMessage({ type: "reset", ...this.told() });
        this.listener.onReset();
      },
      onChange: (change) => {
        this.seq += 1;
        this.channel?.postMessage({ type: "change", change, ...this.told() });
        this.listener.onChange(change);
      },
    });
    this.heartbeat = setInterval(beat, this.times.beat);
    this.connection.start();
  }

  private stepDown(): void {
    clearInterval(this.heartbeat);
    this.connection?.stop();
    this.connection = null;
  }

  private hear(message: TabMessage): void {
    if (message.type === "hello") {
      if (this.leads) this.answer();
      return;
    }
    this.term = Math.max(this.term, message.term);
    if (message.type === "resign") {
      if (this.leader?.from !== message.from) return;
      this.leader = null;
      // Tabs that hear this together must not all lead at once.
      this.expectLeader(Math.random() * this.times.hello);
      return;
    }

    const known = this.leader;
    const same = known?.from === message.from && known.term === message.term;
    if (known && !same && !outranks(message, known)) {
      // An old leader that slept through its replacement. The answer makes it step down.
      if (this.leads) this.answer();
      return;
    }
    if (this.leads) this.stepDown();
    this.leader = { from: message.from, term: message.term };
    this.expectLeader(this.times.gone);

    const next = this.seq + 1;
    const before = this.seq;
    this.seq = message.seq;
    if (message.type === "reset" || !same) this.listener.onReset();
    else if (message.type === "change" && message.seq === next)
      this.listener.onChange(message.change);
    else if (message.type === "change" || message.seq !== before) this.listener.onReset();
    if (message.type === "state") this.setStatus(message.status);
  }

  private answer(): void {
    this.channel?.postMessage({ type: "state", status: this.status, ...this.told() });
  }
}
