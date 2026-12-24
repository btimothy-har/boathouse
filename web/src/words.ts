import type {
  CloseReason,
  Conversation,
  Person,
  PlaceKey,
  Receipt,
  Ticket,
  TicketAction,
  TicketState,
  UpdateKind,
} from "./wire";

export function personName(person: Person): string {
  switch (person.kind) {
    case "human":
      return "You";
    case "program":
      return "Boathouse";
    case "dockmaster":
      return "Dockmaster";
    case "skipper":
      return person.boat.name;
  }
}

/** Two entries by the same one can stand under one name. */
export function samePerson(one: Person, other: Person): boolean {
  if (one.kind === "human" || one.kind === "program") return one.kind === other.kind;
  return "agent_id" in other && one.agent_id === other.agent_id;
}

/** How far a post got with one agent, after the agent's name. */
export const progressWords: Record<Receipt["progress"], string> = {
  posted: "has not seen it yet",
  taken: "has seen it",
  answered: "answered",
};

export type Agent = Extract<Person, { agent_id: unknown }>;

/**
 * The agents a post can name. Each has a direct line, so the list of conversations tells who there is. A skipper does
 * not read channels, and the server refuses to have one told of a post there.
 */
export function agentsToMention(
  conversations: readonly Conversation[],
  place: PlaceKey,
  where: "channel" | "ticket",
): Agent[] {
  return conversations.flatMap((one) =>
    one.kind === "direct" &&
    one.place === place &&
    "agent_id" in one.agent &&
    (where === "ticket" || one.agent.kind === "dockmaster")
      ? [one.agent]
      : [],
  );
}

export const STATES: readonly TicketState[] = [
  "new",
  "ready",
  "claimed",
  "blocked",
  "done",
  "closed",
];

export const stateNames: Record<TicketState, string> = {
  new: "New",
  ready: "Ready",
  claimed: "Claimed",
  blocked: "Blocked",
  done: "Done",
  closed: "Closed",
};

export const reasonNames: Record<CloseReason, string> = {
  merged: "Merged",
  completed: "Completed",
  dropped: "Dropped",
};

/** What an entry did to its ticket, after the name of whoever did it. */
export const changeWords: Record<UpdateKind, string> = {
  filed: "filed this ticket",
  promote: "made it ready",
  rerank: "moved it in the queue",
  claim: "claimed it",
  takeover: "took it over",
  block: "reported it blocked",
  done: "finished it",
  release: "released it",
  release_session_end: "let go of it because the session ended",
  return: "sent it back to ready",
  close: "closed it",
};

export type ActionName = TicketAction["action"];

export interface Offer {
  action: ActionName;
  name: string;
  /** Without one the server refuses. */
  needsText: boolean;
}

const offer = (action: ActionName, name: string, needsText = false): Offer => ({
  action,
  name,
  needsText,
});

/**
 * What the person can do with a ticket as it was last read. It only decides which buttons there are: the server
 * decides whether an action goes through.
 */
export function offersFor(ticket: Pick<Ticket, "state" | "holder">): Offer[] {
  const own = ticket.holder?.kind === "human";
  const close = offer("close", "Close");
  switch (ticket.state) {
    case "new":
      return [offer("promote", "Make ready"), close];
    case "ready":
      return [offer("claim", "Claim"), offer("rerank", "Move in the queue"), close];
    case "claimed":
    case "blocked":
      if (!own) return [close];
      return [
        offer("finish", "Finish", true),
        ticket.state === "claimed"
          ? offer("block", "Report blocked", true)
          : offer("claim", "Pick up again"),
        offer("release", "Release", true),
        close,
      ];
    case "done":
      return [close, offer("return", "Send back")];
    case "closed":
      return [];
  }
}

const time = new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit" });
const day = new Intl.DateTimeFormat("en-GB", { weekday: "long", day: "numeric", month: "long" });
const full = new Intl.DateTimeFormat("en-GB", { dateStyle: "medium", timeStyle: "short" });

export const clock = (at: number) => time.format(at);
export const fullTime = (at: number) => full.format(at);

const midnight = (at: number) => new Date(at).setHours(0, 0, 0, 0);
export const sameDay = (one: number, other: number) => midnight(one) === midnight(other);

export function dayName(at: number, now: number): string {
  if (sameDay(at, now)) return "Today";
  if (sameDay(at, midnight(now) - 1)) return "Yesterday";
  return day.format(at);
}

/** Labels as typed: separated by commas or spaces. The server says what is wrong with one. */
export const readLabels = (text: string): string[] => text.split(/[\s,]+/).filter(Boolean);

/** Ticket numbers as typed, such as `#5, 7`. Throws in words the person can act on. */
export function readNumbers(text: string): number[] {
  return text
    .split(/[\s,]+/)
    .filter(Boolean)
    .map((word) => {
      const digits = /^#?([1-9]\d{0,8})$/.exec(word)?.[1];
      if (!digits) throw new Error("Write tickets as their numbers, such as 5, 7.");
      return Number(digits);
    });
}
