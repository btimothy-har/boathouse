import { agentMoved, api, queries, useQuery } from "../data";
import { hrefTo } from "../route";
import type { Agent, PlaceKey } from "../wire";
import { agentId, agentStates, leadsFloor } from "../words";

/** The Foreman of a worksite. `undefined` until it is known, and `null` when there is none. */
export function useForeman(place: PlaceKey): Agent | null | undefined {
  const agents = useQuery(queries.agents({ place })).data?.agents;
  return agents && (agents.find(leadsFloor) ?? null);
}

/** Whether nobody is there to read what is written. */
export const isOffline = (foreman: Agent | null | undefined) =>
  foreman === null || foreman?.state === "ended";

/** Starts the Foreman of a worksite, or the one it had, which goes on where it was. It then reads what waits for it. */
export async function bringOnline(place: PlaceKey, foreman: Agent | null): Promise<void> {
  const had = foreman && agentId(foreman.person);
  const { person } = had ? await api.restartAgent(had) : await api.openFloor({ place });
  const id = agentId(person);
  if (id) agentMoved(place, id);
}

/** What the Foreman is doing, as a dot and a word, with the way to its page once it has one. */
export function Presence({ foreman }: { foreman: Agent | null }) {
  const id = foreman && agentId(foreman.person);
  const offline = isOffline(foreman);
  const word = foreman && !offline ? agentStates[foreman.state] : "Offline";
  const said = (
    <>
      <span
        class={`presence-dot ${offline ? "offline" : `agent-${foreman?.state}`}`}
        aria-hidden="true"
      />
      <span class="hidden">Foreman · </span>
      {word}
    </>
  );
  if (!id) return <span class="presence">{said}</span>;
  return (
    <a class="presence" href={hrefTo({ view: "agents", agent: id })}>
      {said}
    </a>
  );
}
