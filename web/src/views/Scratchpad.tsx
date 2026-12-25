import { useState } from "preact/hooks";
import { queries, useQuery } from "../data";
import { Markdown } from "../markdown";
import { Time } from "../ui/bits";
import { Loaded } from "../ui/Loaded";
import type { AgentId, WorksiteKey } from "../wire";
import { fullTime } from "../words";

/** What the Foremen of a worksite wrote down, newest first. The person reads it and changes nothing. */
export function Scratchpad({ id, worksite }: { id: AgentId; worksite: WorksiteKey }) {
  const answer = useQuery(queries.scratchpad(id, worksite));
  const [struck, setStruck] = useState(false);
  return (
    <div class="session-body notes">
      <Loaded answer={answer}>
        {({ entries }) => {
          const shown = entries.filter((one) => struck || one.struck_at === null).reverse();
          return (
            <>
              {entries.some((one) => one.struck_at !== null) && (
                <label>
                  <input
                    type="checkbox"
                    checked={struck}
                    onChange={(event) => setStruck(event.currentTarget.checked)}
                  />{" "}
                  Show struck notes
                </label>
              )}
              {shown.length === 0 && <p class="quiet">There are no notes here.</p>}
              <ul class="transcript" aria-label="Notes">
                {shown.map((note) => (
                  <li key={note.id} class={note.struck_at === null ? "note" : "note struck"}>
                    <p class="post-head">
                      <strong>S{note.id}</strong>{" "}
                      {note.standing_rule && <span class="state">Standing rule</span>}{" "}
                      <Time at={note.at}>{fullTime(note.at)}</Time>
                    </p>
                    <Markdown text={note.text} worksite={worksite} />
                    {note.evidence && (
                      <details>
                        <summary>Evidence</summary>
                        <Markdown text={note.evidence} worksite={worksite} />
                      </details>
                    )}
                    {note.struck_at !== null && (
                      <p class="quiet">
                        Struck <Time at={note.struck_at}>{fullTime(note.struck_at)}</Time>
                        {note.struck_reason && `: ${note.struck_reason}`}
                      </p>
                    )}
                  </li>
                ))}
              </ul>
            </>
          );
        }}
      </Loaded>
    </div>
  );
}
