import { useState } from "preact/hooks";
import { agentMoved, queries, useQuery } from "../data";
import { hrefTo } from "../route";
import { AgentBadge } from "../ui/bits";
import type { PlaceKey } from "../wire";
import { agentId, agentOffers, leadsDock } from "../words";
import { OpenDockDialog } from "./Agents";
import { StopButton } from "./Session";

/** Who reads a place's channels and what it is doing, with a way to interrupt it. */
export function DockLine({ place }: { place: PlaceKey }) {
  const [opening, setOpening] = useState(false);
  const agents = useQuery(queries.agents({ place })).data?.agents;
  const label = useQuery(queries.places()).data?.places.find((one) => one.key === place)?.label;
  // The channel can be read and written without it, so there is nothing to say until it is known.
  if (!agents) return null;
  const dockmaster = agents.find(leadsDock);
  const id = dockmaster && agentId(dockmaster.person);

  return (
    <section class="dock-line" aria-label="Dock">
      {id ? (
        <>
          <a href={hrefTo({ view: "agents", agent: id })}>Dockmaster</a>
          <AgentBadge agent={dockmaster} />
          {agentOffers(dockmaster).includes("stop") && (
            <StopButton key={`${dockmaster.state} ${dockmaster.since}`} id={id} />
          )}
        </>
      ) : (
        <>
          <span class="quiet">No dock is open here.</span>
          <button type="button" class="button small" onClick={() => setOpening(true)}>
            Open a dock
          </button>
        </>
      )}
      {opening && (
        <OpenDockDialog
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
