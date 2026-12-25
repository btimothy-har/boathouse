import { useState } from "preact/hooks";
import { agentMoved, api, queries, useQuery } from "../data";
import { go, hrefTo } from "../route";
import { AgentBadge } from "../ui/bits";
import { Field, FormDialog } from "../ui/Dialog";
import { Split } from "../ui/Shell";
import { useTitle } from "../ui/title";
import type { Agent, AgentId, JobLevel, Place } from "../wire";
import { agentId, leadsFloor, personName } from "../words";
import { ByPlace } from "./places";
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
  const agents = useQuery(queries.agents({ place: null, closed }));

  return (
    <div class="sidebar">
      <h1 class="sidebar-title">Agents</h1>
      <ByPlace answer={agents} none="Add a place under Channels first. Agents work in one.">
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
  const [opening, setOpening] = useState<"floor" | "job" | null>(null);
  // A job needs a floor, and a place has one at a time.
  const hasFloor = agents.some((one) => leadsFloor(one));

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
                  {one.level && <span class="quiet"> {one.level}</span>}
                </span>
                <AgentBadge agent={one} />
              </a>
            </li>
          );
        })}
      </ul>
      <button type="button" class="link" onClick={() => setOpening(hasFloor ? "job" : "floor")}>
        {hasFloor ? "Open a job" : "Start a Foreman"}
      </button>
      {opening === "floor" && (
        <OpenFloorDialog place={place} onOpened={show} onClose={() => setOpening(null)} />
      )}
      {opening === "job" && <OpenJobDialog place={place} onClose={() => setOpening(null)} />}
    </section>
  );
}

function show(agent: Agent) {
  const id = agentId(agent.person);
  if (!id) return;
  agentMoved(agent.place, id);
  go({ view: "agents", agent: id });
}

export const OpenFloorDialog = ({
  place,
  onOpened,
  onClose,
}: {
  place: Pick<Place, "key" | "label">;
  onOpened: (foreman: Agent) => void;
  onClose: () => void;
}) => (
  <FormDialog
    title={`Start a Foreman in ${place.label}`}
    submit="Open"
    onClose={onClose}
    onSubmit={async () => onOpened(await api.openFloor({ place: place.key }))}
  >
    <p>This starts a Foreman, the agent that files, orders and hands out tickets here.</p>
  </FormDialog>
);

function OpenJobDialog({ place, onClose }: { place: Place; onClose: () => void }) {
  const [name, setName] = useState("");
  const [level, setLevel] = useState<JobLevel>("default");
  return (
    <FormDialog
      title={`Open a job in ${place.label}`}
      submit="Open"
      onClose={onClose}
      onSubmit={async () => show(await api.openJob({ place: place.key, name, level }))}
    >
      <p>This makes a copy of the repository and starts an Operator in it.</p>
      <Field label="Name">
        <input
          required
          value={name}
          autocomplete="off"
          autocapitalize="off"
          onInput={(event) => setName(event.currentTarget.value)}
        />
      </Field>
      <Field label="Level" hint="Which model it gets. The settings say which one that is.">
        <select value={level} onChange={(event) => setLevel(event.currentTarget.value as JobLevel)}>
          <option value="high">High</option>
          <option value="default">Default</option>
          <option value="low">Low</option>
        </select>
      </Field>
    </FormDialog>
  );
}
