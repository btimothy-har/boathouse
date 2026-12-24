import { useState } from "preact/hooks";
import { api, queries, ticketsMoved, useQuery } from "../data";
import { go, hrefTo } from "../route";
import { Labels } from "../ui/bits";
import { Failure, useSending } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import { Empty, Page } from "../ui/Shell";
import type { ActOnTicket, Agent, AgentId, Place, PlaceKey, Ticket, TicketState } from "../wire";
import { agentId, isWith, personName, reasonNames, STATES, stateNames } from "../words";
import { AddPlaceDialog } from "./places";

export interface BoardProps {
  place: PlaceKey | null;
  label: string | null;
  agent: AgentId | null;
  closed: boolean;
}

export function BoardView(props: BoardProps) {
  const places = useQuery(queries.places());
  const [adding, setAdding] = useState(false);
  const agents = useQuery(queries.agents({ place: props.place })).data?.agents ?? [];
  const none = places.data?.places.length === 0;

  return (
    <Page
      title="Board"
      tools={
        !none && (
          <a class="button strong" href={hrefTo({ view: "file", place: props.place })}>
            File a ticket
          </a>
        )
      }
    >
      <Loaded answer={places}>
        {(held) =>
          none ? (
            <Empty title="No places yet">
              <p>A place is a repository, or a folder in one. Tickets belong to it.</p>
              <button type="button" class="button strong" onClick={() => setAdding(true)}>
                Add a place
              </button>
            </Empty>
          ) : (
            <>
              <Filters {...props} places={held.places} agents={agents} />
              <Tickets {...props} places={held.places} agents={agents} />
            </>
          )
        }
      </Loaded>
      {adding && <AddPlaceDialog onClose={() => setAdding(false)} />}
    </Page>
  );
}

function Filters({ places, agents, ...filter }: BoardProps & { places: Place[]; agents: Agent[] }) {
  const labels = useQuery(filter.place ? queries.labels(filter.place) : null);
  const show = (changed: Partial<BoardProps>) => go({ view: "board", ...filter, ...changed });
  const names = labels.data?.labels.map((label) => label.name) ?? [];
  // A label from the address stays choosable even when no ticket has it any more.
  if (filter.label && !names.includes(filter.label)) names.unshift(filter.label);
  const labelOf = (key: PlaceKey) => places.find((place) => place.key === key)?.label ?? key;
  const known = agents.some((agent) => agentId(agent.person) === filter.agent);

  return (
    <div class="filters">
      <select
        aria-label="Place"
        value={filter.place ?? ""}
        onChange={(event) =>
          show({ place: event.currentTarget.value || null, label: null, agent: null })
        }
      >
        <option value="">Every place</option>
        {places.map((place) => (
          <option key={place.key} value={place.key}>
            {place.label}
          </option>
        ))}
      </select>
      {names.length > 0 && (
        <select
          aria-label="Label"
          value={filter.label ?? ""}
          onChange={(event) => show({ label: event.currentTarget.value || null })}
        >
          <option value="">Every label</option>
          {names.map((name) => (
            <option key={name} value={name}>
              {name}
            </option>
          ))}
        </select>
      )}
      {(agents.length > 0 || filter.agent) && (
        <select
          aria-label="Agent"
          value={filter.agent ?? ""}
          onChange={(event) =>
            show({ agent: (event.currentTarget.value || null) as AgentId | null })
          }
        >
          <option value="">Every agent</option>
          {filter.agent && !known && <option value={filter.agent}>An agent that is closed</option>}
          {agents.map(({ person, place }) => (
            <option key={agentId(person)} value={agentId(person) ?? ""}>
              {personName(person)}
              {!filter.place && places.length > 1 && ` in ${labelOf(place)}`}
            </option>
          ))}
        </select>
      )}
      <label>
        <input
          type="checkbox"
          checked={filter.closed}
          onChange={(event) => show({ closed: event.currentTarget.checked })}
        />{" "}
        Closed
      </label>
    </div>
  );
}

function Tickets({
  place,
  label,
  agent,
  closed,
  places,
  agents,
}: BoardProps & { places: Place[]; agents: Agent[] }) {
  // Named in full only when closed ones are wanted: the server leaves them out by itself.
  const answer = useQuery(queries.tickets({ place, label, ...(closed && { states: STATES }) }));
  const states = STATES.filter((state) => closed || state !== "closed");
  // The server has no such filter, so it is done here, on what it sent.
  const person = agents.find((one) => agentId(one.person) === agent)?.person;
  const shown = (ticket: Ticket) => agent === null || isWith(ticket, agent, person);
  const placeNames = place ? null : new Map(places.map((one) => [one.key, one.label]));

  return (
    <Loaded answer={answer}>
      {({ tickets, more }) => (
        <>
          {more && (
            <p class="quiet board-more">
              There are more tickets than fit here. Choose a place or a label.
            </p>
          )}
          <div class="board">
            {states.map((state) => (
              <Column
                key={state}
                state={state}
                tickets={tickets.filter((ticket) => ticket.state === state && shown(ticket))}
                all={tickets}
                placeNames={placeNames}
              />
            ))}
          </div>
        </>
      )}
    </Loaded>
  );
}

function Column({
  state,
  tickets,
  all,
  placeNames,
}: {
  state: TicketState;
  tickets: Ticket[];
  /** Also those that are not shown. They count for the order of the queue. */
  all: Ticket[];
  placeNames: Map<PlaceKey, string> | null;
}) {
  return (
    <section class="column" aria-label={stateNames[state]}>
      <h2>
        {stateNames[state]} <span class="quiet">{tickets.length}</span>
      </h2>
      <ul>
        {tickets.map((ticket) => (
          <Card
            key={`${ticket.place} ${ticket.number}`}
            ticket={ticket}
            placeName={placeNames?.get(ticket.place) ?? null}
            last={!all.some((other) => isBehind(other, ticket))}
          />
        ))}
      </ul>
    </section>
  );
}

const isBehind = (one: Ticket, other: Ticket) =>
  one.place === other.place && (one.rank ?? 0) > (other.rank ?? 0);

function Card({
  ticket,
  placeName,
  last,
}: {
  ticket: Ticket;
  placeName: string | null;
  /** No other ticket of its place on this board stands behind it in the queue. */
  last: boolean;
}) {
  const { place, number, rank, open_waits: waits, children } = ticket;
  const who = ticket.holder ? personName(ticket.holder) : ticket.assigned_to?.name;

  return (
    <li class="card">
      <a href={hrefTo({ view: "ticket", place, number })}>
        <span class="quiet">#{number}</span> {ticket.title}
      </a>
      <p class="card-facts">
        {placeName && <span>{placeName}</span>}
        <Labels labels={ticket.labels} />
        {who && <span>{ticket.holder ? who : `for ${who}`}</span>}
        {ticket.closed_as && <span>{reasonNames[ticket.closed_as]}</span>}
        {waits.length > 0 && (
          <span>waits for {waits.map((waited) => `#${waited}`).join(", ")}</span>
        )}
        {children.all > 0 && (
          <span>
            {children.closed} of {children.all} under it closed
          </span>
        )}
      </p>
      {ticket.state === "new" && (
        <QuickMoves ticket={ticket} moves={[["Make ready", { action: "promote" }]]} />
      )}
      {rank !== null && (
        <QuickMoves
          ticket={ticket}
          moves={[
            ...(rank > 1 ? [["Up", { action: "rerank", rank: rank - 1 }] as Move] : []),
            ...(last ? [] : [["Down", { action: "rerank", rank: rank + 1 }] as Move]),
          ]}
        />
      )}
    </li>
  );
}

type Move = [name: string, action: ActOnTicket];

/** Moves that need no words, right on the card. The rest are on the ticket's page. */
function QuickMoves({ ticket, moves }: { ticket: Ticket; moves: Move[] }) {
  return (
    <div class="card-moves">
      {moves.map(([name, action]) => (
        <QuickMove key={name} name={name} ticket={ticket} action={action} />
      ))}
    </div>
  );
}

function QuickMove({
  name,
  ticket,
  action,
}: {
  name: string;
  ticket: Ticket;
  action: ActOnTicket;
}) {
  const { place, number } = ticket;
  const moving = useSending(async () => {
    await api.act(place, number, action);
    ticketsMoved(place);
  });
  return (
    <>
      <button
        type="button"
        class="button small"
        aria-label={`${name}: #${number}`}
        disabled={moving.sending}
        onClick={() => void moving.send()}
      >
        {name}
      </button>
      <Failure message={moving.failure} />
    </>
  );
}
