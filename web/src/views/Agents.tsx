import { useState } from "preact/hooks";
import { queries, useQuery } from "../data";
import { hrefTo } from "../route";
import { AgentBadge } from "../ui/bits";
import { Split } from "../ui/Shell";
import { useTitle } from "../ui/title";
import type { Agent, AgentId, Place } from "../wire";
import { agentId, personName } from "../words";
import { AddPlaceDialog, ByPlace, Worksite } from "./places";
import { SessionPage } from "./Session";

export function AgentsView({ agent }: { agent: AgentId | null }) {
  useTitle(agent ? null : "Agents");
  return (
    <Split name="Agents" list={<Fleet open={agent} />}>
      {agent && <SessionPage key={agent} id={agent} />}
    </Split>
  );
}

function Fleet({ open }: { open: AgentId | null }) {
  const [closed, setClosed] = useState(false);
  const [adding, setAdding] = useState(false);
  const agents = useQuery(queries.agents({ place: null, closed }));

  return (
    <div class="sidebar">
      <h1 class="sidebar-title">Agents</h1>
      <ByPlace answer={agents} none="Add a worksite to start: a repository, or a folder in one.">
        {(place, all) => (
          <PlaceAgents
            key={place.key}
            place={place}
            open={open}
            agents={all.agents.filter((one) => one.place === place.key)}
          />
        )}
      </ByPlace>
      <div class="sidebar-foot">
        <button type="button" class="link" onClick={() => setAdding(true)}>
          Add a worksite
        </button>
        <label>
          <input
            type="checkbox"
            checked={closed}
            onChange={(event) => setClosed(event.currentTarget.checked)}
          />{" "}
          Show closed agents
        </label>
      </div>
      {adding && <AddPlaceDialog onClose={() => setAdding(false)} />}
    </div>
  );
}

function PlaceAgents({
  place,
  agents,
  open,
}: {
  place: Place;
  agents: Agent[];
  open: AgentId | null;
}) {
  return (
    <section class="place-group" aria-label={place.label}>
      <header>
        <h2>
          <Worksite place={place.key} size="large" />
        </h2>
      </header>
      <ul>
        {agents.map((one) => {
          const id = agentId(one.person);
          if (!id) return null;
          return (
            <li key={id}>
              <a
                href={hrefTo({ view: "agents", agent: id })}
                class="row"
                aria-current={id === open ? "page" : undefined}
              >
                <span class="row-name">
                  {personName(one.person)}
                  {one.holds.length > 0 && (
                    <span class="quiet">
                      {" "}
                      {one.holds.map((ticket) => `#${ticket.number}`).join(", ")}
                    </span>
                  )}
                  {one.level && <span class="quiet"> {one.level}</span>}
                </span>
                <AgentBadge agent={one} />
              </a>
            </li>
          );
        })}
      </ul>
      {agents.length === 0 && <p class="quiet">No agent is here.</p>}
    </section>
  );
}
