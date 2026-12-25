import { useCallback, useState } from "preact/hooks";
import type { WorksiteKey } from "./wire";

const storageKey = (worksite: WorksiteKey) => `hopper:folded:${worksite}`;

/** Whether a category of the sidebar is folded. This browser remembers it, unless it refuses storage. */
export function useFolded(worksite: WorksiteKey): [boolean, (folded: boolean) => void] {
  const [folded, setFolded] = useState(() => {
    try {
      return localStorage.getItem(storageKey(worksite)) !== null;
    } catch {
      return false;
    }
  });
  const change = useCallback(
    (next: boolean) => {
      setFolded(next);
      try {
        if (next) localStorage.setItem(storageKey(worksite), "1");
        else localStorage.removeItem(storageKey(worksite));
      } catch {
        // It stays as it is on this page.
      }
    },
    [worksite],
  );
  return [folded, change];
}
