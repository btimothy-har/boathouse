import type {
  ActOnPlan,
  ActOnTicket,
  AddPlace,
  Agent,
  AgentId,
  AgentsResponse,
  AssignResponse,
  AssignTicket,
  Change,
  Conversation,
  ConversationsResponse,
  EditChannel,
  EditSettings,
  EditTicket,
  EnginesResponse,
  EntriesResponse,
  ErrorKind,
  ErrorResponse,
  FileTicket,
  LabelsResponse,
  Me,
  OpenBoat,
  OpenChannel,
  OpenDock,
  Place,
  PlaceKey,
  PlacesResponse,
  Plan,
  PlansResponse,
  Post,
  PostsResponse,
  PressKey,
  Screen,
  SettingsResponse,
  Ticket,
  TicketDetail,
  TicketNumber,
  TicketState,
  TicketsResponse,
  TranscriptResponse,
  WaitingResponse,
  WritePost,
} from "../wire";

/** Why a request did not work. The message can always be shown as it is. */
export class ApiError extends Error {
  readonly kind: ErrorKind | "unreachable";

  constructor(kind: ErrorKind | "unreachable", message: string) {
    super(message);
    this.name = "ApiError";
    this.kind = kind;
  }
}

/** Whether the answer got lost, so that nobody knows if the request was carried out. */
const isUnreachable = (error: unknown) => error instanceof ApiError && error.kind === "unreachable";

/** Waits for something that is not safe to do twice. When its answer got lost, it says to `look` before a next try. */
export async function mayBeLost(answer: Promise<unknown>, look: string): Promise<void> {
  try {
    await answer;
  } catch (error) {
    if (!isUnreachable(error)) throw error;
    throw new Error(
      `The answer got lost, so this may have happened or not. ${look} before you try again.`,
    );
  }
}

export type Fetch = (path: string, init?: RequestInit) => Promise<Response>;

async function failure(response: Response): Promise<ApiError> {
  try {
    const body = (await response.json()) as Partial<ErrorResponse>;
    if (typeof body.error === "string" && typeof body.message === "string") {
      return new ApiError(body.error, body.message);
    }
  } catch {
    // Something in between answered, not Boathouse.
  }
  return new ApiError("unreachable", `Boathouse could not be reached (${response.status}).`);
}

/** One request. `onSignedOut` hears of every answer that says the sign-in is over. */
export function createRequest(
  fetch: Fetch,
  onSignedOut: () => void,
): <T>(method: string, path: string, body?: unknown) => Promise<T> {
  return async <T>(method: string, path: string, body?: unknown) => {
    let response: Response;
    try {
      response = await fetch(path, {
        method,
        ...(body !== undefined && {
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(body),
        }),
      });
    } catch {
      throw new ApiError("unreachable", "Boathouse did not answer. Try again.");
    }
    if (!response.ok) {
      const error = await failure(response);
      if (error.kind === "unauthorized") onSignedOut();
      throw error;
    }
    if (response.status === 204) return undefined as T;
    try {
      return (await response.json()) as T;
    } catch {
      throw new ApiError("unreachable", "The answer was cut short. Try again.");
    }
  };
}

type Params = Record<string, string | number | boolean | null | undefined>;

export function withQuery(path: string, params: Params): string {
  const query = new URLSearchParams();
  for (const [name, value] of Object.entries(params)) {
    if (value !== null && value !== undefined) query.set(name, String(value));
  }
  const text = query.toString();
  return text ? `${path}?${text}` : path;
}

/** Something to read, and which changes make it worth reading again. */
export interface Query<T> {
  path: string;
  touchedBy: (change: Change, held: T) => boolean;
}

const aboutTickets = (change: Change) => change.type.startsWith("ticket_");
const within = (place: PlaceKey | null, change: Change) => place === null || change.place === place;

export const queries = {
  me: (): Query<Me> => ({ path: "/api/v1/me", touchedBy: () => false }),

  places: (): Query<PlacesResponse> => ({
    path: "/api/v1/places",
    touchedBy: (change) => change.type === "place_added",
  }),

  settings: (): Query<SettingsResponse> => ({
    path: "/api/v1/settings",
    touchedBy: () => false,
  }),

  engines: (): Query<EnginesResponse> => ({ path: "/api/v1/engines", touchedBy: () => false }),

  tickets: (filter: {
    place: PlaceKey | null;
    label?: string | null;
    states?: readonly TicketState[];
  }): Query<TicketsResponse> => ({
    path: withQuery("/api/v1/tickets", {
      place: filter.place,
      label: filter.label,
      state: filter.states?.join(","),
    }),
    touchedBy: (change) => aboutTickets(change) && within(filter.place, change),
  }),

  // Tickets around it are part of the answer, so any ticket in the place counts.
  ticket: (place: PlaceKey, number: TicketNumber): Query<TicketDetail> => ({
    path: withQuery(`/api/v1/tickets/${number}`, { place }),
    touchedBy: (change) => aboutTickets(change) && within(place, change),
  }),

  labels: (place: PlaceKey): Query<LabelsResponse> => ({
    path: withQuery("/api/v1/labels", { place }),
    touchedBy: (change) => aboutTickets(change) && within(place, change),
  }),

  conversations: (archived = false): Query<ConversationsResponse> => ({
    path: withQuery("/api/v1/conversations", { archived: archived || null }),
    touchedBy: (change) =>
      change.type !== "scratchpad_changed" &&
      change.type !== "place_added" &&
      change.type !== "plan_changed",
  }),

  // An agent carries the tickets it holds.
  agents: (filter: { place: PlaceKey | null; closed?: boolean }): Query<AgentsResponse> => ({
    path: withQuery("/api/v1/agents", { place: filter.place, closed: filter.closed || null }),
    touchedBy: (change) =>
      (change.type === "agent_changed" || aboutTickets(change)) && within(filter.place, change),
  }),

  agent: (id: AgentId): Query<Agent> => ({
    path: `/api/v1/agents/${id}`,
    touchedBy: (change, held) =>
      change.type === "agent_changed"
        ? change.agent_id === id
        : aboutTickets(change) && within(held.place, change),
  }),

  scratchpad: (id: AgentId, place: PlaceKey): Query<EntriesResponse> => ({
    path: `/api/v1/agents/${id}/scratchpad`,
    touchedBy: (change) => change.type === "scratchpad_changed" && change.place === place,
  }),

  /** Every plan of one agent, also those that are over. */
  plansOf: (agent: AgentId, place: PlaceKey): Query<PlansResponse> => ({
    path: withQuery("/api/v1/plans", { agent, over: true }),
    touchedBy: (change) => change.type === "plan_changed" && change.place === place,
  }),

  plan: (id: number): Query<Plan> => ({
    path: `/api/v1/plans/${id}`,
    touchedBy: (change) => change.type === "plan_changed" && change.plan_id === id,
  }),

  waiting: (): Query<WaitingResponse> => ({
    path: "/api/v1/waiting",
    touchedBy: (change) =>
      change.type === "posted" ||
      change.type === "agent_changed" ||
      change.type === "plan_changed" ||
      aboutTickets(change),
  }),

  posts: (conversation: number): Query<PostsResponse> => ({
    path: `/api/v1/conversations/${conversation}/posts`,
    touchedBy: (change, held) => {
      if ("conversation_id" in change) return change.conversation_id === conversation;
      // Closing an agent withdraws what it asked.
      if (change.type === "agent_changed") {
        return held.posts.some(
          ({ ask, author }) =>
            ask?.state === "open" && "agent_id" in author && author.agent_id === change.agent_id,
        );
      }
      const about = held.conversation;
      return (
        about.kind === "ticket" &&
        "number" in change &&
        change.number === about.number &&
        change.place === about.place
      );
    },
  }),
};

export function createApi(request: ReturnType<typeof createRequest>) {
  const ticketPath = (place: PlaceKey, number: TicketNumber, rest = "") =>
    withQuery(`/api/v1/tickets/${number}${rest}`, { place });

  return {
    signOut: () => request<void>("POST", "/api/v1/sign-out"),
    addPlace: (body: AddPlace) => request<Place>("POST", "/api/v1/places", body),
    editSettings: (body: EditSettings) =>
      request<SettingsResponse>("PATCH", "/api/v1/settings", body),
    fileTicket: (body: FileTicket) => request<Ticket>("POST", "/api/v1/tickets", body),
    editTicket: (place: PlaceKey, number: TicketNumber, body: EditTicket) =>
      request<TicketDetail>("PATCH", ticketPath(place, number), body),
    act: (place: PlaceKey, number: TicketNumber, body: ActOnTicket) =>
      request<Ticket>("POST", ticketPath(place, number, "/act"), body),
    withdraw: (place: PlaceKey, number: TicketNumber) =>
      request<Ticket>("POST", ticketPath(place, number, "/withdraw")),
    assign: (place: PlaceKey, number: TicketNumber, body: AssignTicket) =>
      request<AssignResponse>("POST", ticketPath(place, number, "/assign"), body),
    openDock: (body: OpenDock) => request<Agent>("POST", "/api/v1/docks", body),
    openBoat: (body: OpenBoat) => request<Agent>("POST", "/api/v1/boats", body),
    stopAgent: (id: AgentId) => request<void>("POST", `/api/v1/agents/${id}/stop`),
    restartAgent: (id: AgentId) => request<Agent>("POST", `/api/v1/agents/${id}/restart`),
    closeAgent: (id: AgentId) => request<Agent>("POST", `/api/v1/agents/${id}/close`),
    screen: (id: AgentId) => request<Screen>("GET", `/api/v1/agents/${id}/screen`),
    pressKey: (id: AgentId, body: PressKey) =>
      request<void>("POST", `/api/v1/agents/${id}/keys`, body),
    /** Without `from`, the transcript from its beginning. */
    transcript: (id: AgentId, from: string | null) =>
      request<TranscriptResponse>("GET", withQuery(`/api/v1/agents/${id}/transcript`, { from })),
    actOnPlan: (id: number, body: ActOnPlan) =>
      request<Plan>("POST", `/api/v1/plans/${id}/act`, body),
    openChannel: (body: OpenChannel) => request<Conversation>("POST", "/api/v1/channels", body),
    editChannel: (id: number, body: EditChannel) =>
      request<Conversation>("PATCH", `/api/v1/channels/${id}`, body),
    olderPosts: (conversation: number, before: number) =>
      request<PostsResponse>(
        "GET",
        withQuery(`/api/v1/conversations/${conversation}/posts`, { before }),
      ),
    writePost: (conversation: number, body: WritePost) =>
      request<Post>("POST", `/api/v1/conversations/${conversation}/posts`, body),
    markRead: (conversation: number, through: number) =>
      request<void>("POST", `/api/v1/conversations/${conversation}/read`, { through }),
  };
}
