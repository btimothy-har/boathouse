import { useCallback, useLayoutEffect, useState } from "preact/hooks";

/** Something half written. */
export interface Draft {
  text: string;
  /**
   * Set once this text has been sent. Sending the same text again carries the same key, so a post whose answer got
   * lost is never written twice. Changing the text makes it another post and drops the key.
   */
  key?: string;
}

const EMPTY: Draft = { text: "" };

const storageKey = (name: string) => `boathouse:draft:${name}`;

// A browser can refuse storage altogether. Drafts then last as long as the page, and typing still works.
function storage(): Storage | null {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null;
  }
}

function parse(stored: string | null): Draft {
  if (stored === null) return EMPTY;
  try {
    const value = JSON.parse(stored) as Partial<Draft> | null;
    if (typeof value?.text !== "string") return EMPTY;
    return typeof value.key === "string"
      ? { text: value.text, key: value.key }
      : { text: value.text };
  } catch {
    return EMPTY;
  }
}

export function loadDraft(name: string): Draft {
  try {
    return parse(storage()?.getItem(storageKey(name)) ?? null);
  } catch {
    return EMPTY;
  }
}

export function saveDraft(name: string, draft: Draft): void {
  try {
    if (draft.text === "") storage()?.removeItem(storageKey(name));
    else storage()?.setItem(storageKey(name), JSON.stringify(draft));
  } catch {
    // Full or refused: the draft stays on the page.
  }
}

/** `crypto.randomUUID` is missing on a page served over plain HTTP from another machine. */
export function newKey(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

/** A draft that survives a reload and follows what is typed in another tab. */
export function useDraft(name: string): [Draft, (draft: Draft) => void] {
  const [draft, setDraft] = useState(() => loadDraft(name));

  useLayoutEffect(() => {
    const follow = (event: StorageEvent) => {
      // `key` is null when everything was cleared at once.
      if (event.key === storageKey(name)) setDraft(parse(event.newValue));
      else if (event.key === null) setDraft(EMPTY);
    };
    window.addEventListener("storage", follow);
    return () => window.removeEventListener("storage", follow);
  }, [name]);

  const change = useCallback(
    (next: Draft) => {
      setDraft(next);
      saveDraft(name, next);
    },
    [name],
  );
  return [draft, change];
}
