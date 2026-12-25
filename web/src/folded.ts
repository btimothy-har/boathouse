import { useCallback, useState } from "preact/hooks";
import type { PlaceKey } from "./wire";

const storageKey = (place: PlaceKey) => `boathouse:folded:${place}`;

/** Whether a category of the sidebar is folded. This browser remembers it, unless it refuses storage. */
export function useFolded(place: PlaceKey): [boolean, (folded: boolean) => void] {
  const [folded, setFolded] = useState(() => {
    try {
      return localStorage.getItem(storageKey(place)) !== null;
    } catch {
      return false;
    }
  });
  const change = useCallback(
    (next: boolean) => {
      setFolded(next);
      try {
        if (next) localStorage.setItem(storageKey(place), "1");
        else localStorage.removeItem(storageKey(place));
      } catch {
        // It stays as it is on this page.
      }
    },
    [place],
  );
  return [folded, change];
}
