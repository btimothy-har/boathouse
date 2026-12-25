import { useLayoutEffect, useMemo, useState } from "preact/hooks";
import type { AgentId, PlaceKey, TicketNumber } from "./wire";

// Addresses live after the `#`, so the server only ever has to answer `/`, and a sign-in that ends there works too.

export type Section = "channels" | "board" | "agents" | "settings";

export type Route =
  | {
      view: "channels";
      conversation: number | null;
      /** A ticket that is open beside the conversation. */
      ticket?: { place: PlaceKey; number: TicketNumber };
    }
  | {
      view: "board";
      place: PlaceKey | null;
      /** Only tickets that have all of them. */
      labels: string[];
      /** Only the tickets under this one. */
      under: TicketNumber | null;
      closed: boolean;
    }
  | { view: "ticket"; place: PlaceKey; number: TicketNumber }
  | { view: "file"; place: PlaceKey | null }
  | { view: "agents"; agent: AgentId | null }
  | { view: "settings" }
  | { view: "unknown" };

export type KnownRoute = Exclude<Route, { view: "unknown" }>;

export const BOARD: Extract<Route, { view: "board" }> = {
  view: "board",
  place: null,
  labels: [],
  under: null,
  closed: false,
};

const UNKNOWN: Route = { view: "unknown" };

const agentIn = (text: string | null | undefined) =>
  text && /^ag_\w+$/.test(text) ? (text as AgentId) : null;

const count = (text: string | undefined) =>
  text && /^[1-9]\d{0,14}$/.test(text) ? Number(text) : null;

export function parseRoute(hash: string): Route {
  const [path = "", search = ""] = hash.replace(/^#?\/?/, "").split(/\?(.*)/s);
  const [first = "", second, ...rest] = path.split("/");
  if (rest.length > 0) return UNKNOWN;
  const query = new URLSearchParams(search);
  const place = query.get("place") || null;

  if (first === "channels") {
    if (!second) return { view: "channels", conversation: null };
    const conversation = count(second);
    if (!conversation) return UNKNOWN;
    const number = count(query.get("ticket") ?? "");
    const ticket = place && number ? { ticket: { place, number } } : {};
    return { view: "channels", conversation, ...ticket };
  }
  if (first === "agents") {
    if (!second) return { view: "agents", agent: null };
    const agent = agentIn(second);
    return agent ? { view: "agents", agent } : UNKNOWN;
  }
  if (first === "tickets") {
    const number = count(second);
    return number && place ? { view: "ticket", place, number } : UNKNOWN;
  }
  if (second) return UNKNOWN;
  switch (first) {
    case "":
    case "board":
      return {
        view: "board",
        place,
        labels: query.getAll("label").filter(Boolean),
        // A number means nothing without its place.
        under: place ? count(query.get("under") ?? "") : null,
        closed: query.get("closed") === "1",
      };
    case "file":
      return { view: "file", place };
    case "settings":
      return { view: "settings" };
    default:
      return UNKNOWN;
  }
}

export function hrefTo(route: KnownRoute): string {
  const query = new URLSearchParams();
  if ("place" in route && route.place) query.set("place", route.place);
  let path: string = route.view;
  if (route.view === "channels" && route.conversation) path = `channels/${route.conversation}`;
  if (route.view === "channels" && route.ticket) {
    query.set("ticket", `${route.ticket.number}`);
    query.set("place", route.ticket.place);
  }
  if (route.view === "agents" && route.agent) path = `agents/${route.agent}`;
  if (route.view === "ticket") path = `tickets/${route.number}`;
  if (route.view === "board") {
    for (const label of route.labels) query.append("label", label);
    if (route.under) query.set("under", `${route.under}`);
    if (route.closed) query.set("closed", "1");
  }
  const search = query.toString();
  return `#/${path}${search ? `?${search}` : ""}`;
}

export function go(route: KnownRoute): void {
  location.hash = hrefTo(route);
}

/** The section that a view belongs to, for the navigation. */
export function sectionOf(route: Route): Section | null {
  switch (route.view) {
    case "ticket":
    case "file":
      return "board";
    case "unknown":
      return null;
    default:
      return route.view;
  }
}

export function useRoute(): Route {
  const [hash, setHash] = useState(() => location.hash);
  // Not `useEffect`: that listens only after the first paint and misses an address that changes before it.
  useLayoutEffect(() => {
    const read = () => setHash(location.hash);
    window.addEventListener("hashchange", read);
    return () => window.removeEventListener("hashchange", read);
  }, []);
  return useMemo(() => parseRoute(hash), [hash]);
}
