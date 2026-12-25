import { useEffect } from "preact/hooks";

/** Escape goes to `back`, which closes what is open beside the page. `null` while nothing is. */
export function useEscape(back: string | null): void {
  useEffect(() => {
    if (back === null) return;
    const close = (event: KeyboardEvent) => {
      const { target } = event;
      const writes = target instanceof HTMLElement && target.matches("input, textarea, select");
      // A dialog over the page closes itself, and a text that is being written stays.
      if (event.key !== "Escape" || writes || document.querySelector("dialog[open]")) return;
      location.hash = back;
    };
    document.addEventListener("keydown", close);
    return () => document.removeEventListener("keydown", close);
  }, [back]);
}
