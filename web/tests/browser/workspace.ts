import type {
  ActOnPlan,
  ActOnTicket,
  Agent,
  AgentId,
  AgentState,
  AssignResponse,
  AssignTicket,
  ChangeBody,
  Conversation,
  EditSettings,
  EditTicket,
  EngineState,
  Entry,
  FileTicket,
  JobLevel,
  LabelsResponse,
  Person,
  Place,
  Plan,
  PlanStage,
  Post,
  PostsResponse,
  Receipt,
  SettingsResponse,
  Ticket,
  TicketDetail,
  TicketRef,
  TicketState,
  TranscriptEntry,
  UpdateKind,
  WaitingResponse,
  WritePost,
} from "../../src/wire";
import { type Call, Refused } from "./stand-in";

const HUMAN: Person = { kind: "human" };
export const OPERATOR: Person = {
  kind: "operator",
  agent_id: "ag_1",
  floor_id: "fl_1",
  job: { id: "jb_1", name: "kestrel" },
};

export const FOREMAN: Person = { kind: "foreman", agent_id: "ag_2", floor_id: "fl_1" };

interface StoredAgent {
  agent: Omit<Agent, "holds">;
  transcript: TranscriptEntry[];
  notes: Entry[];
  screen: string;
  /** What was asked of it, such as `stop` or the name of a key. */
  asked: string[];
}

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

/** How many posts of the person nobody has answered. */
const openPosts = (posts: Post[], channel: boolean) =>
  posts.filter(
    ({ author, change, receipts }) =>
      author.kind === "human" &&
      !change &&
      (channel || receipts.length > 0) &&
      receipts.every((one) => one.progress !== "answered"),
  ).length;

/** Places, tickets and conversations in memory, with just enough of the rules to try the app against. */
export class Workspace {
  readonly places: Place[] = [];
  readonly tickets: StoredTicket[] = [];
  readonly conversations: StoredConversation[] = [];
  readonly agents: StoredAgent[] = [];
  readonly plans: Plan[] = [];
  /** The first does what nobody set. */
  engines: EngineState[] = [{ name: "one", version: "1.2", problem: null, offers: null }];
  settings: SettingsResponse = {
    file: "/home/me/.config/hopper/settings.json",
    version: "1",
    problem: null,
    engines: { foreman: null, operator: null, checker: null },
    place_engines: {},
    models: {},
    place_models: {},
    copies: {},
    check_minutes: 60,
    leftover_days: 30,
    backups: 7,
    log_days: 7,
    port: 7430,
    hosts: [],
    setup: {},
    waits_for_restart: [],
  };
  /** What was written with a key, by that key. */
  private readonly keys = new Map<string, unknown>();
  private lastPost = 0;
  private lastConversation = 0;

  constructor(private readonly tell: (change: ChangeBody & { place: string }) => void) {}

  addPlace(key: string, label = key.split("/").at(-1) ?? key): Place {
    const known = this.places.find((place) => place.key === key);
    if (known) return known;
    const place = { key, label };
    this.places.push(place);
    this.converse(key, { channel: "general", archived_at: null });
    this.tell({ type: "place_added", place: key });
    return place;
  }

  /** Opens the direct line that every agent has from its start. */
  addAgent(place: string, agent: Person, level: JobLevel = "default"): number {
    const conversation_id = this.converse(place, { direct: agent }).id;
    const now = Date.now();
    const copy =
      agent.kind === "operator"
        ? { path: `/copies/${agent.job.name}`, branch: `job/${agent.job.name}` }
        : null;
    this.agents.push({
      agent: {
        person: agent,
        place,
        conversation_id,
        since: now,
        copy,
        level: agent.kind === "operator" ? level : null,
        state: "idle",
      },
      transcript: [],
      notes: [],
      screen: "",
      asked: [],
    });
    this.tell({ type: "agent_changed", agent_id: idOf(agent) ?? "ag_0", place });
    return conversation_id;
  }

  agent(id: string | undefined): StoredAgent {
    const found = this.agents.find((one) => idOf(one.agent.person) === id);
    if (!found) throw new Refused("not_found", "there is no such agent");
    return found;
  }

  note(id: AgentId, text: string, more: Partial<Entry> = {}): Entry {
    const { notes, agent } = this.agent(id);
    const note: Entry = {
      id: notes.length + 1,
      floor_id: "fl_1",
      text,
      standing_rule: false,
      at: Date.now(),
      struck_at: null,
      struck_reason: null,
      ...more,
    };
    notes.push(note);
    this.tell({ type: "scratchpad_changed", entry: note.id, place: agent.place });
    return note;
  }

  setState(id: AgentId, state: AgentState): void {
    const { agent } = this.agent(id);
    Object.assign(agent, state, { since: Date.now() });
    this.tell({ type: "agent_changed", agent_id: id, place: agent.place });
  }

  private seen({ agent }: StoredAgent): Agent {
    const id = idOf(agent.person);
    const holds = this.tickets
      .filter((one) => idOf(one.holder) === id)
      .map(({ number, title, state, closed_as }) => ({ number, title, state, closed_as }));
    return { ...agent, holds } as Agent;
  }

  private assign(place: string, number: number, request: AssignTicket): AssignResponse {
    const ticket = this.ticket(place, number);
    const { holder } = ticket;
    const seen = request.seen_holder;
    const known =
      holder === null ||
      (seen?.kind === holder.kind &&
        (seen.kind !== "operator" ||
          (holder.kind === "operator" && seen.job_id === holder.job.id)));
    if (known) {
      const job = this.agents
        .map((one) => one.agent.person)
        .flatMap((one) => (one.kind === "operator" ? [one.job] : []))
        .find((one) => one.id === request.job_id);
      if (!job) throw new Refused("not_found", "there is no such job");
      ticket.assigned_to = job;
      if (request.text) {
        this.enter(this.conversation(ticket.conversation_id), HUMAN, request.text, null);
      }
      this.tell({ type: "ticket_assigned", number, job_id: job.id, place });
    }
    return { assigned: known, ticket: this.view(ticket) };
  }

  private agentRoute(key: string, id: string, { query, body }: Call): unknown {
    switch (key) {
      case "GET agents":
        return {
          agents: this.agents
            .filter((one) => query.get("closed") === "true" || one.agent.state !== "closed")
            .filter((one) => !query.get("place") || one.agent.place === query.get("place"))
            .map((one) => this.seen(one)),
        };
      case "POST floors":
      case "POST jobs": {
        const { place, name, level } = body as {
          place: string;
          name?: string;
          level?: JobLevel;
        };
        const agent_id: AgentId = `ag_${this.agents.length + 1}`;
        this.addAgent(
          place,
          name
            ? {
                kind: "operator",
                agent_id,
                floor_id: "fl_1",
                job: { id: `jb_${this.agents.length + 1}`, name },
              }
            : { kind: "foreman", agent_id, floor_id: "fl_1" },
          level,
        );
        this.setState(agent_id, { state: "starting" });
        return this.seen(this.agent(agent_id));
      }
      case "GET agents/id":
        return this.seen(this.agent(id));
      case "POST agents/id/stop":
        this.agent(id).asked.push("stop");
        this.setState(id as AgentId, { state: "done" });
        return undefined;
      case "POST agents/id/restart":
        this.agent(id).asked.push("restart");
        this.setState(id as AgentId, { state: "starting" });
        return this.seen(this.agent(id));
      case "POST agents/id/close":
        for (const post of this.conversations.flatMap((one) => one.posts)) {
          if (post.ask?.state === "open" && idOf(post.author) === id) {
            post.ask = { state: "withdrawn" };
          }
        }
        this.setState(id as AgentId, { state: "closed", note: "Everything was committed." });
        return this.seen(this.agent(id));
      case "GET agents/id/scratchpad":
        return { entries: this.agent(id).notes, more: 0 };
      case "GET agents/id/screen":
        return { text: this.agent(id).screen };
      case "POST agents/id/keys":
        this.agent(id).asked.push((body as { key: string }).key);
        return undefined;
      case "GET agents/id/transcript": {
        const from = Number(query.get("from") ?? 0);
        const entries = this.agent(id).transcript.slice(from, from + 100);
        return { entries, next: String(from + entries.length), fresh: false };
      }
      default:
        throw new Refused("not_found", "there is nothing at this address");
    }
  }

  /** A plan of one agent, with one build step unless `more` says otherwise. */
  addPlan(place: string, operator: Person, more: Partial<Plan> = {}): Plan {
    const now = Date.now();
    const plan = {
      id: this.plans.length + 1,
      place,
      operator,
      goals: ["The board shows what comes next"],
      tickets: [],
      steps: [
        {
          kind: "build",
          goal: "Show the queue in order",
          criteria: ["The first ticket is on top"],
          result: null,
          looks: 0,
          look_due: true,
          items: [],
          checks: [],
          ended: null,
        },
      ],
      count: 0,
      created_at: now,
      updated_at: now,
      stage: "working",
      ...more,
    } as Plan;
    this.plans.unshift(plan);
    this.tell({ type: "plan_changed", plan_id: plan.id, place });
    return plan;
  }

  plan(id: number): Plan {
    const found = this.plans.find((one) => one.id === id);
    if (!found) throw new Refused("not_found", "there is no such plan");
    return found;
  }

  setPlan(id: number, stage: PlanStage): Plan {
    const plan = this.plan(id);
    Object.assign(plan, stage, { updated_at: Date.now() });
    this.tell({ type: "plan_changed", plan_id: id, place: plan.place });
    return plan;
  }

  private answerPlan(id: number, request: ActOnPlan): Plan {
    const plan = this.plan(id);
    const text = request.text?.trim() ?? "";
    if (request.action === "stop") {
      if (!text) throw new Refused("invalid", "say why the plan stops");
      return this.setPlan(id, { stage: "stopped", why: text });
    }
    if (plan.stage !== "held" || plan.hold !== request.hold) {
      throw new Refused("conflict", "the plan is not held for that any more: read it again");
    }
    const { kind } = plan.because;
    const again = kind === "check_failed" && request.action === "continue";
    if (!text && !again && request.action !== "approve") {
      throw new Refused("invalid", "say what the operator should do");
    }
    if (again) return this.setPlan(id, { stage: "checking", check: plan.hold + 1 });
    const step = plan.steps.find((one) => one.ended === null);
    if (step && request.action === "approve" && kind !== "change_asked") {
      step.ended = { how: "approved", by: "person", text };
    }
    const over = plan.steps.every((one) => one.ended);
    return this.setPlan(id, { stage: over ? "finished" : "working" });
  }

  /** A Foreman asks the person something, or an Operator its Foreman. */
  ask(conversation: number, text: string, agent: Person): Post {
    const post = this.enter(this.conversation(conversation), agent, text, null);
    post.ask = { state: "open" };
    return post;
  }

  private waiting(): WaitingResponse {
    const asks = this.conversations.flatMap((one) =>
      one.posts
        .filter((post) => post.ask?.state === "open" && post.author.kind === "foreman")
        .map((post) => ({ conversation: this.about(one), post })),
    );
    const plans = this.plans.filter((one) => one.stage === "held");
    const checking = this.plans.filter((one) => one.stage === "checking");
    const waits = new Set([
      ...asks.map(({ post }) => idOf(post.author)),
      ...[...plans, ...checking].map((one) => idOf(one.operator)),
    ]);
    const agents = this.agents
      .map((one) => this.seen(one))
      .filter(({ state, holds, person }) => {
        if (["blocked", "failed", "ended"].includes(state)) return true;
        const rests = state === "idle" || state === "done";
        return rests && holds.length > 0 && !waits.has(idOf(person));
      });
    return { asks: asks.sort((a, b) => a.post.id - b.post.id), plans: plans.reverse(), agents };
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
  /** Somebody saves the file of settings, in an editor or here. */
  setSettings(change: Partial<SettingsResponse>): SettingsResponse {
    const version = `${Number(this.settings.version) + 1}`;
    this.settings = { ...this.settings, ...change, version };
    return this.settings;
  }

  private editSettings({ version, ...change }: EditSettings): SettingsResponse {
    if (version !== this.settings.version) {
      throw new Refused("conflict", "the settings were changed meanwhile: look at them again");
    }
    return this.setSettings(change as Partial<SettingsResponse>);
  }

  route(call: Call): { answer: unknown } | null {
    const { method, path, query, body } = call;
    const [, noun = "", id = "", verb = ""] =
      /^\/api\/v1\/([a-z]+)(?:\/(\d+|ag_\w+))?(?:\/([a-z]+))?$/.exec(path) ?? [];
    const place = query.get("place") ?? "";
    const number = Number(id);
    const answer = (value: unknown) => ({ answer: value });

    const key = `${method} ${noun}${id && "/id"}${verb && `/${verb}`}`;
    if (key === "GET waiting") return answer(this.waiting());
    if (["agents", "floors", "jobs"].includes(noun)) {
      return answer(this.agentRoute(key, id, call));
    }
    switch (key) {
      case "GET settings":
        return answer(this.settings);
      case "PATCH settings":
        return answer(this.editSettings(body as EditSettings));
      case "GET engines":
        return answer({ engines: this.engines });
      case "GET places":
        return answer({ places: this.places });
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
      case "POST tickets/id/assign": {
        const wanted = body as AssignTicket;
        const key = wanted.text ? wanted.key : null;
        return answer(this.once(key, () => this.assign(place, number, wanted)));
      }
      case "GET plans":
        return answer({
          plans: this.plans.filter(
            (one) =>
              (!place || one.place === place) &&
              (!query.get("agent") || idOf(one.operator) === query.get("agent")) &&
              (query.get("over") === "true" || !["finished", "stopped"].includes(one.stage)),
          ),
        });
      case "GET plans/id":
        return answer(this.plan(number));
      case "POST plans/id/act":
        return answer(this.answerPlan(number, body as ActOnPlan));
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

  /** Who a post is for: the ticket's holder, a channel's Foreman, the agent of a direct line, and who is named. */
  private readers(conversation: StoredConversation, author: Person, mentions: AgentId[]): Person[] {
    const { place, about } = conversation;
    const asked = author.kind === "human" ? this.answerAsks(conversation) : [];
    const agents = this.conversations.flatMap((one) =>
      one.place === place && "direct" in one.about ? [one.about.direct] : [],
    );
    const mentioned = mentions.map((id) => {
      const agent = agents.find((one) => idOf(one) === id);
      if (!agent) throw new Refused("not_found", "there is no such agent");
      if ("channel" in about && agent.kind === "operator") {
        throw new Refused("forbidden", "an operator talks in tickets, not in channels");
      }
      return agent;
    });
    const own =
      "direct" in about
        ? about.direct
        : "ticket" in about
          ? this.ticket(place, about.ticket).holder
          : (agents.find((one) => author.kind === "human" && one.kind === "foreman") ?? null);
    const ids = new Set([own, ...mentioned, ...asked].map(idOf));
    ids.delete(idOf(author));
    return [own, ...mentioned, ...asked].filter(
      (one): one is Person => ids.delete(idOf(one)) && !!idOf(one),
    );
  }

  /** Answers with whoever asked. The person's post is about to be the next one. */
  private answerAsks(conversation: StoredConversation): Person[] {
    const open = conversation.posts.filter((post) => post.ask?.state === "open");
    for (const post of open) post.ask = { state: "answered", by: this.lastPost + 1 };
    return open.map((post) => post.author);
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
    const post: Post = {
      id: this.lastPost,
      author,
      at: Date.now(),
      text,
      change,
      receipts,
      ask: null,
    };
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
      unanswered: openPosts(posts, "channel" in about),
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
