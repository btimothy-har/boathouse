import type {
  ActOnPlan,
  Agent,
  AgentId,
  Ask,
  CloseReason,
  Conversation,
  HoldReason,
  Judge,
  Person,
  PlaceKey,
  Plan,
  PlanItem,
  Receipt,
  SeenHolder,
  StepKind,
  Ticket,
  TicketAction,
  TicketState,
  UpdateKind,
  WaitsFor,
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

/** What a conversation is called where it is named in a sentence or a title. */
export function conversationName(conversation: Conversation): string {
  switch (conversation.kind) {
    case "channel":
      return `#${conversation.name}`;
    case "ticket":
      return `#${conversation.number} ${conversation.title}`;
    case "direct":
      return personName(conversation.agent);
  }
}

/** The channel that every place has and keeps. */
export const GENERAL = "general";

/** Posts to read in what the app shows. Agents' direct lines carry news from Boathouse, which nobody has to read. */
export const unreadIn = (conversations: readonly Conversation[]) =>
  conversations.reduce((sum, one) => sum + (one.kind === "direct" ? 0 : one.unread), 0);

/** The parts of a place's category in the sidebar, each in the order it is shown. */
export function inCategory(conversations: readonly Conversation[]) {
  const channels = conversations.filter((one) => one.kind === "channel");
  return {
    // The catch-all is always in the same spot, whatever the others are called.
    channels: [
      ...channels.filter((one) => one.name === GENERAL),
      ...channels.filter((one) => one.name !== GENERAL),
    ],
    tickets: conversations.filter((one) => one.kind === "ticket"),
  };
}

/** What became of a question. A Skipper asks its Dockmaster, and only a Dockmaster asks the person. */
export function askLine({ state }: Ask, author: Person): string {
  if (state === "withdrawn") return "Not needed any more: the agent was closed";
  if (author.kind === "skipper") {
    return state === "open" ? "Waits for the Dockmaster" : "Answered";
  }
  return state === "open" ? "Waits for your answer" : "You answered";
}

/** How far a post got with one agent, after the agent's name. */
export const progressWords: Record<Receipt["progress"], string> = {
  posted: "has not seen it yet",
  taken: "has seen it",
  answered: "answered",
};

export type AgentPerson = Extract<Person, { agent_id: unknown }>;

export const agentId = (person: Person): AgentId | null =>
  "agent_id" in person ? person.agent_id : null;

/**
 * The agents a post can name. Each has a direct line, so the list of conversations tells who there is. A skipper does
 * not read channels, and the server refuses to have one told of a post there.
 */
export function agentsToMention(
  conversations: readonly Conversation[],
  place: PlaceKey,
  where: "channel" | "ticket",
): AgentPerson[] {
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

/** Whether a ticket is with an agent: it holds it, finished it, or it is assigned to the agent's Boat. */
export function isWith(
  ticket: Pick<Ticket, "holder" | "done_by" | "assigned_to">,
  id: AgentId,
  person?: Person,
): boolean {
  const { holder, done_by, assigned_to } = ticket;
  if ([holder, done_by].some((one) => one !== null && agentId(one) === id)) return true;
  return person?.kind === "skipper" && assigned_to?.id === person.boat.id;
}

/** Whether it stopped although it still has something to do. The end of a turn is not the end of the work. */
export const stoppedWithWork = (agent: Agent) =>
  ["idle", "done", "ended"].includes(agent.state) && agent.holds.length > 0;

const agentStates: Record<Agent["state"], string> = {
  starting: "Starting",
  idle: "Idle",
  working: "Working",
  done: "Turn ended",
  blocked: "Waits for you",
  failed: "Failed",
  unknown: "Unknown",
  ended: "Not running",
  closed: "Closed",
};

export function agentState(agent: Agent): string {
  if (!stoppedWithWork(agent)) return agentStates[agent.state];
  return agent.state === "ended" ? "Ended with open work" : "Stopped with open work";
}

const waits: Record<WaitsFor, string> = {
  permission: "It asks for permission at its terminal.",
  question: "It asks a question at its terminal.",
  sign_in: "It needs a sign-in at its terminal.",
  unsaid: "It waits for a person at its terminal.",
};

/** What there is to say about its state, or `null`. */
export function agentLine(agent: Agent): string | null {
  switch (agent.state) {
    case "blocked":
      return `${waits[agent.on]} ${agent.line}`.trim();
    case "failed":
      return agent.line;
    case "unknown":
      return "Nobody can tell what it is doing right now.";
    case "ended":
      return agent.why;
    case "closed":
      return agent.note;
    default:
      return null;
  }
}

/** Whether it is the Dockmaster of a Dock that is open. A place has one at a time. */
export const leadsDock = ({ person, state }: Pick<Agent, "person" | "state">) =>
  person.kind === "dockmaster" && state !== "closed";

/** A word as a shell reads it, quoted when it needs to be. */
const quoted = (word: string) =>
  /^[\p{L}\p{N}/._+@][\p{L}\p{N}/._+@-]*$/u.test(word)
    ? word
    : `'${word.replaceAll("'", "'\\''")}'`;

/** What opens an agent in a terminal, on the machine that Boathouse runs on. */
export function terminalCommand({ person, place }: Pick<Agent, "person" | "place">): string {
  return person.kind === "skipper"
    ? `boathouse open ${quoted(person.boat.name)}`
    : `cd ${quoted(place)} && boathouse open`;
}

export type AgentOffer = "stop" | "restart" | "close";

/** Which buttons there are for an agent. The server decides whether one goes through. */
export function agentOffers({ state }: Pick<Agent, "state">): AgentOffer[] {
  switch (state) {
    case "closed":
      return [];
    case "starting":
      return ["close"];
    case "working":
    case "blocked":
    case "unknown":
      return ["stop", "restart", "close"];
    default:
      return ["restart", "close"];
  }
}

export const planStages: Record<Plan["stage"], string> = {
  working: "Under way",
  checking: "Being checked",
  held: "Waits for an answer",
  finished: "Finished",
  stopped: "Stopped",
};

export const stepKinds: Record<StepKind, string> = {
  research: "Research",
  design: "Design",
  spec: "Spec",
  build: "Build",
};

const judges: Record<Judge, string> = { person: "you", dockmaster: "the Dockmaster" };

/** How a step stands. One that somebody let pass never reads like one that passed its check. */
export type StepStanding = "passed" | "unchecked" | "approved" | "open" | "later";

export function stepStanding({ steps }: Plan, index: number): StepStanding {
  const ended = steps[index]?.ended;
  if (ended) return ended.how;
  return steps.findIndex((step) => step.ended === null) === index ? "open" : "later";
}

export function stepState(plan: Plan, index: number): string {
  const ended = plan.steps[index]?.ended;
  switch (ended?.how) {
    case "passed":
      return "Passed its check";
    case "unchecked":
      return "Done, never checked";
    case "approved":
      return `Not passed, let through by ${judges[ended.by]}`;
  }
  if (plan.stage === "stopped") return "Not done";
  return stepStanding(plan, index) === "open" ? planStages[plan.stage] : "Later";
}

/** What became of something that a Checker found. */
export const itemStates: Record<PlanItem["state"], string> = {
  open: "Not answered yet",
  fixed: "Fixed, says the Skipper",
  declined: "Declined by the Skipper",
  resolved: "Fixed, the Checker agrees",
  accepted: "Let through as it is",
};

/** Why a plan is held, for the person who has to answer. */
export const holdWords: Record<HoldReason["kind"], string> = {
  declined: "The Skipper will not fix something that the Checker says must be fixed.",
  not_settled: "The Checker has looked again and again, and still finds something wrong.",
  check_failed: "The check did not run to its end, so nobody knows whether this step is right.",
  change_asked: "The Skipper wants to change what its work is measured by.",
};

export interface PlanOffer {
  action: ActOnPlan["action"];
  name: string;
  /** Without one the server refuses. */
  needsText: boolean;
}

/** What a held plan can be answered with. The server decides whether an answer goes through. */
export function holdOffers(because: Pick<HoldReason, "kind">): PlanOffer[] {
  const answer = (action: PlanOffer["action"], name: string, needsText = false) => ({
    action,
    name,
    needsText,
  });
  switch (because.kind) {
    case "declined":
      return [answer("approve", "Let it be"), answer("refuse", "Have it fixed", true)];
    case "not_settled":
      return [
        answer("continue", "Give a direction", true),
        answer("approve", "Let the step through"),
      ];
    case "check_failed":
      return [answer("continue", "Check again"), answer("approve", "Let it through unchecked")];
    case "change_asked":
      return [answer("approve", "Agree"), answer("refuse", "Refuse", true)];
  }
}

export const isOver = ({ stage }: Pick<Plan, "stage">) =>
  stage === "finished" || stage === "stopped";

/** Who held a ticket when it was last read, as an assignment names them. */
export function seenHolder(holder: Person | null): SeenHolder | null {
  switch (holder?.kind) {
    case "human":
      return { kind: "human" };
    case "dockmaster":
      return { kind: "dockmaster", agent_id: holder.agent_id };
    case "skipper":
      return { kind: "skipper", boat_id: holder.boat.id };
    default:
      return null;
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
