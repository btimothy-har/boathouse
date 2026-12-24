import { useLayoutEffect, useState } from "preact/hooks";

// Addresses live after the `#`, so the server only ever has to answer `/`, and a sign-in that ends there works too.

export type Section = "waiting" | "channels" | "board" | "agents";

export type Route =
  | { view: "waiting" }
  | { view: "channels"; conversation: number | null }
  | { view: "board" }
  | { view: "agents" }
  | { view: "unknown" };

export function parseRoute(hash: string): Route {
  const [first = "", second, ...rest] = hash.replace(/^#?\/?/, "").split("/");
  if (rest.length > 0) return { view: "unknown" };
  if (first === "channels") {
    if (!second) return { view: "channels", conversation: null };
    if (/^[1-9]\d{0,15}$/.test(second)) return { view: "channels", conversation: Number(second) };
    return { view: "unknown" };
  }
  if (second) return { view: "unknown" };
  switch (first) {
    case "":
      return { view: "board" };
    case "waiting":
    case "board":
    case "agents":
      return { view: first };
    default:
      return { view: "unknown" };
  }
}

export function hrefTo(route: Exclude<Route, { view: "unknown" }>): string {
  if (route.view === "channels" && route.conversation !== null) {
    return `#/channels/${route.conversation}`;
  }
  return `#/${route.view}`;
}

export function useRoute(): Route {
  const [route, setRoute] = useState(() => parseRoute(location.hash));
  // Not `useEffect`: that listens only after the first paint and misses an address that changes before it.
  useLayoutEffect(() => {
    const read = () => setRoute(parseRoute(location.hash));
    window.addEventListener("hashchange", read);
    return () => window.removeEventListener("hashchange", read);
  }, []);
  return route;
}
