import { useMemo, useState } from "preact/hooks";
import { api } from "../data";
import { Markdown } from "../markdown";
import { POLL, usePolling } from "../polling";
import { type Item, itemsOf, withMore } from "../transcript";
import { Time } from "../ui/bits";
import { Failure } from "../ui/Dialog";
import type { Agent, AgentId, TranscriptEntry } from "../wire";
import { clock, personName } from "../words";
import { FromTheEnd } from "./Conversation";

const SHOWN = 200;

/** What was said and done in the session of an agent, as it goes on. */
export function Transcript({ id, agent }: { id: AgentId; agent: Agent }) {
  const [entries, setEntries] = useState<readonly TranscriptEntry[] | null>(null);
  const [shown, setShown] = useState(SHOWN);
  const read = useMemo(() => {
    let next: string | null = null;
    let caughtUp = false;
    return async (stopped: () => boolean) => {
      const answer = await api.transcript(id, next);
      if (stopped()) return POLL;
      next = answer.next;
      setEntries((held) => withMore(held ?? [], answer));
      // Page after page up to the end, and calmly from then on, however much the agent writes.
      if (answer.fresh) caughtUp = false;
      if (answer.entries.length === 0) caughtUp = true;
      return caughtUp ? POLL : 0;
    };
  }, [id]);
  const failure = usePolling(read);
  const items = useMemo(() => itemsOf(entries ?? []), [entries]);
  const from = Math.max(0, items.length - shown);

  return (
    <div class="session-body">
      <Failure message={failure} />
      {entries === null && !failure && <p class="loading">Loading…</p>}
      <FromTheEnd>
        {from > 0 && (
          <div class="older">
            <button type="button" class="button" onClick={() => setShown(shown + SHOWN)}>
              Show earlier entries
            </button>
          </div>
        )}
        {entries !== null && items.length === 0 && (
          <p class="quiet session-empty">Nothing has happened in this session yet.</p>
        )}
        <ol class="transcript" aria-label="Session">
          {items.slice(from).map((item, index) => (
            // Entries are only ever added at the end, so a place in the list is a name.
            <li key={from + index} class={`entry entry-${item.kind}`}>
              <Entry item={item} agent={agent} />
            </li>
          ))}
        </ol>
      </FromTheEnd>
    </div>
  );
}

const At = ({ at }: { at: number | null }) =>
  at === null ? null : <Time at={at}>{clock(at)}</Time>;

function Entry({ item, agent }: { item: Item; agent: Agent }) {
  switch (item.kind) {
    case "told":
    case "said":
      return (
        <>
          <p class="post-head">
            <strong>{item.kind === "told" ? "Told" : personName(agent.person)}</strong>{" "}
            <At at={item.at} />
          </p>
          <Markdown text={item.text} worksite={agent.worksite} />
        </>
      );
    case "thought":
      return (
        <details>
          <summary>
            Thought <At at={item.at} />
          </summary>
          <Markdown text={item.text} worksite={agent.worksite} />
        </details>
      );
    case "shortened":
      return (
        <details>
          <summary>
            The conversation was shortened <At at={item.at} />
          </summary>
          <Markdown text={item.summary} worksite={agent.worksite} />
        </details>
      );
    case "called":
      return (
        <details>
          <summary>
            <code>{item.tool}</code>{" "}
            <span class={item.result?.failed ? "failure" : "quiet"}>
              {item.result ? (item.result.failed ? "failed" : "done") : "no answer yet"}
            </span>{" "}
            <At at={item.at} />
          </summary>
          <pre>{JSON.stringify(item.arguments, null, 2)}</pre>
          {item.result && <pre>{item.result.text}</pre>}
        </details>
      );
    case "returned":
      return (
        <details>
          <summary>
            An answer to an earlier call <At at={item.at} />
          </summary>
          <pre>{item.text}</pre>
        </details>
      );
    case "failed":
      return (
        <p class="failure">
          {item.text} <At at={item.at} />
        </p>
      );
  }
}
