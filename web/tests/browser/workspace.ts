import type {
  ActOnTicket,
  AgentId,
  ChangeBody,
  Conversation,
  EditTicket,
  FileTicket,
  LabelsResponse,
  Person,
  Place,
  Post,
  PostsResponse,
  Receipt,
  Ticket,
  TicketDetail,
  TicketRef,
  TicketState,
  UpdateKind,
  WritePost,
} from "../../src/wire";
import { type Call, Refused } from "./stand-in";

const HUMAN: Person = { kind: "human" };
export const SKIPPER: Person = {
  kind: "skipper",
  agent_id: "ag_1",
  dock_id: "dk_1",
  boat: { id: "bt_1", name: "kestrel" },
};

export const DOCKMASTER: Person = { kind: "dockmaster", agent_id: "ag_2", dock_id: "dk_1" };

const idOf = (person: Person | null) =>
  person && "agent_id" in person ? person.agent_id : undefined;

interface StoredConversation {
  id: number;
  place: string;
  about: { channel: string; archived_at: number | null } | { ticket: number } | { direct: Person };
  posts: Post[];
  read_through: number;
}

type StoredTicket = Ticket & { waits_for: number[] };

/** Places, tickets and conversations in memory, with just enough of the rules to try the app against. */
export class Workspace {
  readonly places: Omit<Place, "open_tickets" | "unread">[] = [];
  readonly tickets: StoredTicket[] = [];
  readonly conversations: StoredConversation[] = [];
  /** What was written with a key, by that key. */
  private readonly keys = new Map<string, unknown>();
  private lastPost = 0;
  private lastConversation = 0;

  constructor(private readonly tell: (change: ChangeBody & { place: string }) => void) {}

  addPlace(key: string, label = key.split("/").at(-1) ?? key): Place {
    if (!this.places.some((place) => place.key === key)) {
      this.places.push({ key, label, added_at: Date.now() });
      this.converse(key, { channel: "general", archived_at: null });
      this.tell({ type: "place_added", place: key });
    }
    return this.place(key);
  }

  /** Opens the direct line that every agent has from its start. */
  addAgent(place: string, agent: Person): number {
    return this.converse(place, { direct: agent }).id;
  }

  /** The agent takes a post, and answers it when there is a text to answer with. */
  take(conversation: number, post: number, agent: Person, answer?: string): void {
    const found = this.conversation(conversation);
    const receipts = found.posts.find((one) => one.id === post)?.receipts ?? [];
    const index = receipts.findIndex((one) => idOf(one.agent) === idOf(agent));
    if (index < 0) throw new Error("that post is not for that agent");
    const at = Date.now();
    receipts[index] =
      answer === undefined
        ? { agent, progress: "taken", at }
        : { agent, progress: "answered", at, by: this.enter(found, agent, answer, null).id };
    this.tell({
      type: "receipt",
      conversation_id: conversation,
      post_id: post,
      place: found.place,
    });
  }

  file(request: FileTicket, author: Person = HUMAN): Ticket {
    const { place, title, body } = request;
    if (!title.trim() || !body.trim()) throw new Refused("invalid", "a ticket needs words");
    return this.once(request.key, () => {
      const number = this.tickets.filter((ticket) => ticket.place === place).length + 1;
      const conversation = this.converse(place, { ticket: number });
      const now = Date.now();
      const ticket: StoredTicket = {
        place,
        number,
        conversation_id: conversation.id,
        title,
        body,
        state: "new",
        rank: null,
        holder: null,
        held_since: null,
        assigned_to: null,
        done_by: null,
        closed_as: null,
        filed_by: author,
        parent: request.parent ?? null,
        children: { all: 0, closed: 0 },
        open_waits: [],
        waits_for: request.waits_for ?? [],
        labels: (request.labels ?? []).map((name) => ({ name, colour: "cyan" })),
        branch: null,
        pull: null,
        created_at: now,
        updated_at: now,
      };
      this.tickets.push(ticket);
      this.enter(conversation, author, "", "filed");
      this.tell({ type: "ticket_filed", number, place });
      return this.view(ticket);
    });
  }

  post(
    conversation: number,
    text: string,
    author: Person = HUMAN,
    key?: string | null,
    mentions: AgentId[] = [],
  ): Post {
    const found = this.conversation(conversation);
    if ("channel" in found.about && found.about.archived_at !== null) {
      throw new Refused("conflict", "this channel is archived: open it again first");
    }
    if (!text.trim() || text.length > 8000) {
      throw new Refused("invalid", "a post needs a text of 1 to 8000 characters");
    }
    return this.once(key, () =>
      this.enter(found, author, text, null, this.readers(found, author, mentions)),
    );
  }

  act(place: string, number: number, request: ActOnTicket, author: Person = HUMAN): Ticket {
    const ticket = this.ticket(place, number);
    const text = request.text ?? "";
    const needsText = ["block", "finish", "release"].includes(request.action);
    if (needsText && !text) throw new Refused("invalid", "this update needs a text");
    const from: Record<ActOnTicket["action"], TicketState[]> = {
      promote: ["new"],
      rerank: ["ready"],
      claim: ["ready", "blocked"],
      block: ["claimed"],
      finish: ["claimed", "blocked"],
      release: ["claimed", "blocked"],
      return: ["done"],
      close: ["new", "ready", "claimed", "blocked", "done"],
    };
    if (!from[request.action].includes(ticket.state)) {
      throw new Refused("conflict", `ticket #${number} is ${ticket.state}`);
    }

    const queue = this.tickets
      .filter((one) => one.place === place && one.rank !== null && one !== ticket)
      .sort((a, b) => (a.rank ?? 0) - (b.rank ?? 0));
    const held = { holder: author, held_since: Date.now() };
    const free = { holder: null, held_since: null };
    const steps: Record<ActOnTicket["action"], [TicketState, UpdateKind, Partial<Ticket>]> = {
      promote: ["ready", "promote", {}],
      rerank: ["ready", "rerank", {}],
      claim: ["claimed", "claim", held],
      block: ["blocked", "block", {}],
      finish: ["done", "done", { ...free, done_by: author }],
      release: ["ready", "release", free],
      return: ["ready", "return", { done_by: null }],
      close: ["closed", "close", { ...free, done_by: null }],
    };
    const [state, kind, changed] = steps[request.action];
    Object.assign(ticket, changed, { state, rank: null, updated_at: Date.now() });
    if (request.action === "close") ticket.closed_as = request.reason;
    if (request.pull) ticket.pull = request.pull;
    if (state === "ready") {
      const rank = ("rank" in request ? request.rank : null) ?? 1;
      queue.splice(rank - 1, 0, ticket);
    }
    queue.forEach((one, index) => {
      one.rank = index + 1;
    });
    this.enter(this.conversation(ticket.conversation_id), author, text, kind);
    this.tell({ type: "ticket_moved", number, state, place });
    return this.view(ticket);
  }

  /** Answers a request, or `null` when it is about something else. */
  route({ method, path, query, body }: Call): { answer: unknown } | null {
    const [, noun = "", id = "", verb = ""] =
      /^\/api\/v1\/([a-z]+)(?:\/(\d+))?(?:\/([a-z]+))?$/.exec(path) ?? [];
    const place = query.get("place") ?? "";
    const number = Number(id);
    const answer = (value: unknown) => ({ answer: value });

    switch (`${method} ${noun}${id && "/id"}${verb && `/${verb}`}`) {
      case "GET places":
        return answer({ places: this.places.map((one) => this.place(one.key)) });
      case "POST places": {
        const { key, label } = body as { key: string; label?: string };
        if (!key.startsWith("/")) throw new Refused("invalid", "a place is a full path");
        return answer(this.addPlace(key, label ?? undefined));
      }
      case "GET tickets": {
        const states = query.get("state")?.split(",");
        const label = query.get("label");
        const tickets = this.tickets.filter(
          (one) =>
            (!place || one.place === place) &&
            (states ? states.includes(one.state) : one.state !== "closed") &&
            (!label || one.labels.some((has) => has.name === label)),
        );
        tickets.sort((a, b) => (a.rank ?? 0) - (b.rank ?? 0) || a.number - b.number);
        return answer({ tickets: tickets.map((one) => this.view(one)), more: false });
      }
      case "POST tickets":
        return answer(this.file(body as FileTicket));
      case "GET tickets/id":
        return answer(this.detail(place, number));
      case "PATCH tickets/id": {
        const { labels, ...rest } = body as EditTicket;
        const ticket = this.ticket(place, number);
        Object.assign(ticket, rest);
        if (labels) ticket.labels = labels.map((name) => ({ name, colour: "cyan" }));
        this.tell({ type: "ticket_edited", number, place });
        return answer(this.detail(place, number));
      }
      case "POST tickets/id/act":
        return answer(this.act(place, number, body as ActOnTicket));
      case "GET labels":
        return answer(this.labels(place));
      case "GET conversations": {
        const archived = query.get("archived") === "true";
        const all = this.conversations.map((one) => this.about(one));
        return answer({
          conversations: all
            .filter((one) => one.kind !== "channel" || archived || one.archived_at === null)
            .filter((one) => one.kind !== "ticket" || one.state !== "closed" || one.unread > 0),
        });
      }
      case "POST channels": {
        const { place: where, name } = body as { place: string; name: string };
        const made = this.converse(where, { channel: name, archived_at: null });
        this.tell({ type: "channel_changed", conversation_id: made.id, place: where });
        return answer(this.about(made));
      }
      case "PATCH channels/id": {
        const found = this.conversation(number);
        if ("channel" in found.about) {
          const { archived } = body as { archived: boolean };
          found.about.archived_at = archived ? Date.now() : null;
        }
        this.tell({ type: "channel_changed", conversation_id: number, place: found.place });
        return answer(this.about(found));
      }
      case "GET conversations/id/posts": {
        const found = this.conversation(number);
        const before = Number(query.get("before") ?? Number.MAX_SAFE_INTEGER);
        const all = found.posts.filter((post) => post.id < before);
        const posts = all.slice(-50);
        const page: PostsResponse = {
          conversation: this.about(found),
          posts,
          older: posts.length < all.length,
        };
        return answer(page);
      }
      case "POST conversations/id/posts": {
        const { text, key, mentions } = body as WritePost;
        return answer(this.post(number, text, HUMAN, key, mentions));
      }
      case "POST conversations/id/read": {
        const found = this.conversation(number);
        found.read_through = Math.max(found.read_through, (body as { through: number }).through);
        this.tell({ type: "read", conversation_id: number, place: found.place });
        return answer(undefined);
      }
      default:
        return null;
    }
  }

  private once<T>(key: string | null | undefined, write: () => T): T {
    if (!key) return write();
    if (!this.keys.has(key)) this.keys.set(key, write());
    return this.keys.get(key) as T;
  }

  private converse(place: string, about: StoredConversation["about"]): StoredConversation {
    this.lastConversation += 1;
    const made = { id: this.lastConversation, place, about, posts: [], read_through: 0 };
    this.conversations.push(made);
    return made;
  }

  /** Who a post is for: the ticket's holder, the agent of a direct line, and everybody mentioned. */
  private readers(
    { place, about }: StoredConversation,
    author: Person,
    mentions: AgentId[],
  ): Person[] {
    const agents = this.conversations.flatMap((one) =>
      one.place === place && "direct" in one.about ? [one.about.direct] : [],
    );
    const mentioned = mentions.map((id) => {
      const agent = agents.find((one) => idOf(one) === id);
      if (!agent) throw new Refused("not_found", "there is no such agent");
      if ("channel" in about && agent.kind === "skipper") {
        throw new Refused("forbidden", "a skipper talks in tickets, not in channels");
      }
      return agent;
    });
    const own =
      "direct" in about
        ? about.direct
        : "ticket" in about
          ? this.ticket(place, about.ticket).holder
          : null;
    const ids = new Set([idOf(own), ...mentioned.map(idOf)]);
    ids.delete(idOf(author));
    return [own, ...mentioned].filter((one): one is Person => ids.delete(idOf(one)) && !!idOf(one));
  }

  private enter(
    conversation: StoredConversation,
    author: Person,
    text: string,
    change: UpdateKind | null,
    readers: Person[] = [],
  ): Post {
    this.lastPost += 1;
    const receipts = readers.map((agent): Receipt => ({ agent, progress: "posted" }));
    const post: Post = { id: this.lastPost, author, at: Date.now(), text, change, receipts };
    conversation.posts.push(post);
    const { id, place, about } = conversation;
    this.tell({
      type: "posted",
      conversation_id: id,
      post_id: post.id,
      place,
      ...("ticket" in about && { ticket: about.ticket }),
    });
    return post;
  }

  private place(key: string): Place {
    const place = this.places.find((one) => one.key === key);
    if (!place) throw new Refused("not_found", "there is no such place");
    const own = this.conversations.filter((one) => one.place === key);
    return {
      ...place,
      open_tickets: this.tickets.filter((one) => one.place === key && one.state !== "closed")
        .length,
      unread: own.reduce((sum, one) => sum + this.about(one).unread, 0),
    };
  }

  private ticket(place: string, number: number): StoredTicket {
    const found = this.tickets.find((one) => one.place === place && one.number === number);
    if (!found) throw new Refused("not_found", `there is no ticket #${number}`);
    return found;
  }

  private conversation(id: number): StoredConversation {
    const found = this.conversations.find((one) => one.id === id);
    if (!found) throw new Refused("not_found", "there is no such conversation");
    return found;
  }

  private view({ waits_for: waits, ...ticket }: StoredTicket): Ticket {
    const under = this.tickets.filter(
      (one) => one.place === ticket.place && one.parent === ticket.number,
    );
    return {
      ...ticket,
      children: { all: under.length, closed: under.filter((one) => one.closed_as).length },
      open_waits: waits.filter((number) => this.ticket(ticket.place, number).state !== "closed"),
    };
  }

  private detail(place: string, number: number): TicketDetail {
    const ticket = this.ticket(place, number);
    const ref = (one: StoredTicket): TicketRef => ({
      number: one.number,
      title: one.title,
      state: one.state,
      closed_as: one.closed_as,
    });
    return {
      ...this.view(ticket),
      parent_ticket: ticket.parent === null ? null : ref(this.ticket(place, ticket.parent)),
      child_tickets: this.tickets
        .filter((one) => one.place === place && one.parent === number)
        .map(ref),
      waits_for: ticket.waits_for.map((waited) => ref(this.ticket(place, waited))),
      links: ticket.pull
        ? [{ kind: "pull", value: ticket.pull, author: HUMAN, at: ticket.updated_at }]
        : [],
    };
  }

  private about({ id, place, about, posts, read_through }: StoredConversation): Conversation {
    const shared = {
      id,
      place,
      read_through,
      unread: posts.filter((post) => post.id > read_through && post.author.kind !== "human").length,
      last_post_at: posts.at(-1)?.at ?? null,
    };
    if ("channel" in about) {
      return { ...shared, kind: "channel", name: about.channel, archived_at: about.archived_at };
    }
    if ("direct" in about) return { ...shared, kind: "direct", agent: about.direct };
    const { number, title, state } = this.ticket(place, about.ticket);
    return { ...shared, kind: "ticket", number, title, state };
  }

  private labels(place: string): LabelsResponse {
    const open = new Map<string, number>();
    for (const ticket of this.tickets) {
      if (ticket.place !== place) continue;
      for (const { name } of ticket.labels) {
        open.set(name, (open.get(name) ?? 0) + (ticket.state === "closed" ? 0 : 1));
      }
    }
    return {
      labels: [...open].sort().map(([name, count]) => ({ name, colour: "cyan", open: count })),
    };
  }
}
