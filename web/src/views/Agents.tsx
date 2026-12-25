import { useState } from "preact/hooks";
import { agentMoved, api, queries, useQuery } from "../data";
import { go, hrefTo } from "../route";
import { AgentBadge } from "../ui/bits";
import { Field, FormDialog } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import { Split } from "../ui/Shell";
import { useTitle } from "../ui/title";
import type { Agent, AgentId, Place } from "../wire";
import { agentId, leadsDock, personName } from "../words";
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
  const places = useQuery(queries.places());
  const agents = useQuery(queries.agents({ place: null, closed }));

  return (
    <div class="sidebar">
      <h1 class="sidebar-title">Agents</h1>
      <Loaded answer={places}>
        {(held) => (
          <Loaded answer={agents}>
            {(all) => (
              <>
                {held.places.length === 0 && (
                  <p class="quiet">Add a place under Channels first. Agents work in one.</p>
                )}
                {held.places.map((place) => (
                  <PlaceAgents
                    key={place.key}
                    place={place}
                    open={open}
                    agents={all.agents.filter((one) => one.place === place.key)}
                  />
                ))}
              </>
            )}
          </Loaded>
        )}
      </Loaded>
      <div class="sidebar-foot">
        <label>
          <input
            type="checkbox"
            checked={closed}
            onChange={(event) => setClosed(event.currentTarget.checked)}
          />{" "}
          Show closed agents
        </label>
      </div>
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
  const [opening, setOpening] = useState<"dock" | "boat" | null>(null);
  // A boat needs a dock, and a place has one at a time.
  const docked = agents.some((one) => leadsDock(one));

  return (
    <section class="place-group" aria-label={place.label}>
      <header>
        <h2 title={place.key}>{place.label}</h2>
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
                </span>
                <AgentBadge agent={one} />
              </a>
            </li>
          );
        })}
      </ul>
      <button type="button" class="link" onClick={() => setOpening(docked ? "boat" : "dock")}>
        {docked ? "Open a boat" : "Open a dock"}
      </button>
      {opening === "dock" && (
        <OpenDockDialog place={place} onOpened={show} onClose={() => setOpening(null)} />
      )}
      {opening === "boat" && <OpenBoatDialog place={place} onClose={() => setOpening(null)} />}
    </section>
  );
}

function show(agent: Agent) {
  const id = agentId(agent.person);
  if (!id) return;
  agentMoved(agent.place, id);
  go({ view: "agents", agent: id });
}

export const OpenDockDialog = ({
  place,
  onOpened,
  onClose,
}: {
  place: Pick<Place, "key" | "label">;
  onOpened: (dockmaster: Agent) => void;
  onClose: () => void;
}) => (
  <FormDialog
    title={`Open a dock in ${place.label}`}
    submit="Open"
    onClose={onClose}
    onSubmit={async () => onOpened(await api.openDock({ place: place.key }))}
  >
    <p>This starts a Dockmaster, the agent that files, orders and hands out tickets here.</p>
  </FormDialog>
);

function OpenBoatDialog({ place, onClose }: { place: Place; onClose: () => void }) {
  const [name, setName] = useState("");
  return (
    <FormDialog
      title={`Open a boat in ${place.label}`}
      submit="Open"
      onClose={onClose}
      onSubmit={async () => show(await api.openBoat({ place: place.key, name }))}
    >
      <p>This makes a copy of the repository and starts a Skipper in it.</p>
      <Field label="Name">
        <input
          required
          value={name}
          autocomplete="off"
          autocapitalize="off"
          onInput={(event) => setName(event.currentTarget.value)}
        />
      </Field>
    </FormDialog>
  );
}
