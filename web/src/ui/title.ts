import { useEffect } from "preact/hooks";

/** Names the browser's tab after what is on the page. `null` leaves that to something else on it. */
export function useTitle(name: string | null): void {
  useEffect(() => {
    if (name) document.title = `${name} · Boathouse`;
  }, [name]);
}
