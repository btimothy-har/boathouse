import type { TranscriptEntry, TranscriptResponse } from "./wire";

type Called = Extract<TranscriptEntry, { kind: "called" }>;
type Returned = Extract<TranscriptEntry, { kind: "returned" }>;

/** An entry as it is shown. A tool call stands together with what came back, however much later that was. */
export type Item =
  | Exclude<TranscriptEntry, Called | Returned>
  | (Called & { result: Returned | null })
  /** What came back from a call that is not here, for example because the conversation was shortened since. */
  | (Returned & { alone: true });

/** Takes in what came after the entries that are held. */
export const withMore = (
  held: readonly TranscriptEntry[],
  answer: TranscriptResponse,
): readonly TranscriptEntry[] => {
  if (answer.fresh) return answer.entries;
  return answer.entries.length === 0 ? held : [...held, ...answer.entries];
};

export function itemsOf(entries: readonly TranscriptEntry[]): Item[] {
  const items: Item[] = [];
  const open = new Map<string, Called & { result: Returned | null }>();
  for (const entry of entries) {
    if (entry.kind === "called") {
      const call = { ...entry, result: null };
      open.set(entry.call, call);
      items.push(call);
    } else if (entry.kind === "returned") {
      const call = open.get(entry.call);
      if (call) call.result = entry;
      else items.push({ ...entry, alone: true });
      open.delete(entry.call);
    } else {
      items.push(entry);
    }
  }
  return items;
}
