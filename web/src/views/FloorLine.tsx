import { useState } from "preact/hooks";
import { agentMoved, api, queries, useQuery } from "../data";
import { hrefTo } from "../route";
import { AgentBadge } from "../ui/bits";
import { ActionButton } from "../ui/Dialog";
import type { PlaceKey } from "../wire";
import { agentId, agentOffers, leadsFloor } from "../words";
import { OpenFloorDialog } from "./Agents";

/** Who reads a place's channels and what it is doing, with a way to interrupt it. */
export function FloorLine({ place }: { place: PlaceKey }) {
  const [opening, setOpening] = useState(false);
  const agents = useQuery(queries.agents({ place })).data?.agents;
  const label = useQuery(queries.places()).data?.places.find((one) => one.key === place)?.label;
  // The channel can be read and written without it, so there is nothing to say until it is known.
  if (!agents) return null;
  const foreman = agents.find(leadsFloor);
  const id = foreman && agentId(foreman.person);

  return (
    <section class="floor-line" aria-label="Floor">
      {id ? (
        <>
          <a href={hrefTo({ view: "agents", agent: id })}>Foreman</a>
          <AgentBadge agent={foreman} />
          {agentOffers(foreman).includes("stop") && (
            <ActionButton
              key={`${foreman.state} ${foreman.since}`}
              name="Stop"
              look="button small"
              action={() => api.stopAgent(id)}
            />
          )}
        </>
      ) : (
        <>
          <span class="quiet">No floor is open here.</span>
          <button type="button" class="button small" onClick={() => setOpening(true)}>
            Start a Foreman
          </button>
        </>
      )}
      {opening && (
        <OpenFloorDialog
          place={{ key: place, label: label ?? place }}
          onOpened={(made) => {
            const opened = agentId(made.person);
            if (opened) agentMoved(place, opened);
          }}
          onClose={() => setOpening(false)}
        />
      )}
    </section>
  );
}
