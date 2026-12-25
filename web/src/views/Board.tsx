import { useRef, useState } from "preact/hooks";
import { api, queries, ticketsMoved, useQuery } from "../data";
import { type Drop, dropOn, rankAt } from "../moves";
import { BOARD, go, hrefTo, type KnownRoute } from "../route";
import { Labels, Progress } from "../ui/bits";
import { ActionButton, Failure } from "../ui/Dialog";
import { useEscape } from "../ui/escape";
import { Loaded } from "../ui/Loaded";
import { Empty, Page } from "../ui/Shell";
import type {
  ActOnTicket,
  Ticket,
  TicketLabel,
  TicketNumber,
  TicketState,
  Worksite,
  WorksiteKey,
} from "../wire";
import { personName, reasonNames, STATES, stateNames, type TicketOffer } from "../words";
import { TicketPage } from "./Ticket";
import { ActionDialog } from "./ticket-dialogs";
import { AddPlaceDialog, WorksiteMark } from "./worksites";

export type Board = Extract<KnownRoute, { view: "board" }>;
const ticketKey = (worksite: WorksiteKey, number: TicketNumber) => `${number} ${worksite}`;
type OpenTicket = { worksite: WorksiteKey; number: TicketNumber };

/** The board, with the open ticket beside it. A phone shows one of the two. */
export function BoardView({ board, open }: { board: Board; open: OpenTicket | null }) {
  const worksites = useQuery(queries.worksites());
  const [adding, setAdding] = useState(false);
  const none = worksites.data?.worksites.length === 0;
  const back = hrefTo(board);

  useEscape(open && back);

  return (
    <div class={open ? "board-split open" : "board-split"}>
      <div class="board-main">
        <Page
          title="Board"
          tools={
            !none && (
              <a class="button strong" href={hrefTo({ view: "file", worksite: board.worksite })}>
                File a ticket
              </a>
            )
          }
        >
          <Loaded answer={worksites}>
            {(held) =>
              none ? (
                <Empty title="No worksites yet">
                  <p>A worksite is a repository, or a folder in one. Tickets belong to it.</p>
                  <button type="button" class="button strong" onClick={() => setAdding(true)}>
                    Add a worksite
                  </button>
                </Empty>
              ) : (
                <Tickets board={board} worksites={held.worksites} open={open} />
              )
            }
          </Loaded>
          {adding && <AddPlaceDialog onClose={() => setAdding(false)} />}
        </Page>
      </div>
      {open && (
        <div class="board-ticket">
          <TicketPage
            key={ticketKey(open.worksite, open.number)}
            worksite={open.worksite}
            number={open.number}
            back={back}
          />
        </div>
      )}
    </div>
  );
}

function Tickets({
  board,
  worksites,
  open,
}: {
  board: Board;
  worksites: Worksite[];
  open: OpenTicket | null;
}) {
  const { worksite, labels, under, closed } = board;
  // Named in full only when closed ones are wanted: the server leaves them out by itself.
  const answer = useQuery(
    queries.tickets({ worksite, label: null, ...(closed && { states: STATES }) }),
  );

  const held = answer.data?.tickets ?? [];
  const byKey = new Map(held.map((one) => [ticketKey(one.worksite, one.number), one]));
  const parentOf = ({ worksite, parent }: Ticket) =>
    parent === null ? undefined : byKey.get(ticketKey(worksite, parent));
  // A ticket under another is on that one's own board. A filter looks for it wherever it is, and one whose parent is
  // not here has no other place to be.
  const searches = labels.length > 0;
  const fits = (ticket: Ticket) =>
    (under === null ? searches || !parentOf(ticket) : ticket.parent === under) &&
    labels.every((name) => ticket.labels.some((label) => label.name === name));

  return (
    <>
      {worksite && under && <Trail board={board} worksite={worksite} number={under} />}
      <Filters board={board} worksites={worksites} tickets={held} />
      <Loaded answer={answer}>
        {({ tickets, more }) => (
          <>
            {more && (
              <p class="quiet board-more">
                There are more tickets than fit here. Choose a worksite.
              </p>
            )}
            <Columns
              states={STATES.filter((state) => closed || state !== "closed")}
              tickets={tickets.filter(fits)}
              facts={{ board, open, inEvery: worksite === null && worksites.length > 1 }}
            />
          </>
        )}
      </Loaded>
    </>
  );
}

/** Which ticket the board is under, and the way back up. */
function Trail({
  board,
  worksite,
  number,
}: {
  board: Board;
  worksite: WorksiteKey;
  number: TicketNumber;
}) {
  const ticket = useQuery(queries.ticket(worksite, number)).data;
  const parent = ticket?.parent_ticket;
  return (
    <nav class="trail" aria-label="Where this board is">
      <a href={hrefTo({ ...BOARD, worksite: board.worksite })}>All tickets</a>
      {parent && (
        <>
          <span aria-hidden="true">›</span>
          <a href={hrefTo({ ...board, under: parent.number })}>
            #{parent.number} {parent.title}
          </a>
        </>
      )}
      <span aria-hidden="true">›</span>
      <a href={hrefTo({ view: "ticket", worksite, number })} aria-current="location">
        #{number} {ticket?.title}
      </a>
      {ticket && <Progress {...ticket.children} />}
    </nav>
  );
}

function Filters({
  board,
  worksites,
  tickets,
}: {
  board: Board;
  worksites: Worksite[];
  tickets: Ticket[];
}) {
  const show = (changed: Partial<Board>) => go({ ...board, ...changed });
  const labels = new Map<string, TicketLabel>();
  // One from the address stays choosable even when no ticket has it any more.
  for (const name of board.labels) labels.set(name, { name, colour: "cyan" });
  for (const label of tickets.flatMap((one) => one.labels)) labels.set(label.name, label);
  const sorted = [...labels.values()].sort((a, b) => a.name.localeCompare(b.name));
  const toggled = (name: string) =>
    board.labels.includes(name)
      ? board.labels.filter((one) => one !== name)
      : [...board.labels, name];

  return (
    <div class="filters">
      {worksites.length > 1 && (
        <select
          aria-label="Worksite"
          value={board.worksite ?? ""}
          onChange={(event) =>
            show({ worksite: event.currentTarget.value || null, labels: [], under: null })
          }
        >
          <option value="">Every worksite</option>
          {worksites.map((worksite) => (
            <option key={worksite.key} value={worksite.key}>
              {worksite.label}
            </option>
          ))}
        </select>
      )}
      {sorted.length > 0 && (
        <fieldset class="chips">
          <legend class="hidden">Labels</legend>
          {sorted.map(({ name, colour }) => (
            <button
              key={name}
              type="button"
              class={`chip label label-${colour}`}
              aria-pressed={board.labels.includes(name)}
              onClick={() => show({ labels: toggled(name) })}
            >
              {name}
            </button>
          ))}
        </fieldset>
      )}
      <label>
        <input
          type="checkbox"
          checked={board.closed}
          onChange={(event) => show({ closed: event.currentTarget.checked })}
        />{" "}
        Closed
      </label>
    </div>
  );
}

/** What a card shows besides its ticket. */
interface Facts {
  board: Board;
  open: OpenTicket | null;
  /** Whether tickets of every worksite are shown, so that each has to say which one it is in. */
  inEvery: boolean;
}

/** Where a dragged card would land: before the card at `index` of a column. */
interface Gap {
  state: TicketState;
  index: number;
}

function Columns({
  states,
  tickets,
  facts,
}: {
  states: readonly TicketState[];
  tickets: Ticket[];
  facts: Facts;
}) {
  const [dragged, setDragged] = useState<Ticket | null>(null);
  const [gap, setGap] = useState<Gap | null>(null);
  const [asking, setAsking] = useState<{ ticket: Ticket; offer: TicketOffer } | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const inState = (state: TicketState) => tickets.filter((ticket) => ticket.state === state);

  const land = (ticket: Ticket, { state, index }: Gap): Drop | null =>
    dropOn(ticket, state, rankAt(ticket, inState(state), index));

  const drop = async () => {
    const ticket = dragged;
    const found = ticket && gap && land(ticket, gap);
    setDragged(null);
    setGap(null);
    if (!ticket || !found) return;
    setFailure(null);
    if ("ask" in found) {
      setAsking({ ticket, offer: found.ask });
      return;
    }
    // It was put back where it came from.
    if (found.act.action === "rerank" && found.act.rank === ticket.rank) return;
    try {
      await api.act(ticket.worksite, ticket.number, found.act);
    } catch (error) {
      setFailure(error instanceof Error ? error.message : "That did not work. Try again.");
    } finally {
      ticketsMoved(ticket.worksite);
    }
  };

  return (
    <>
      <div class="board-more">
        <Failure message={failure} />
      </div>
      <div class={dragged ? "board dragging" : "board"}>
        {states.map((state) => (
          <Column
            key={state}
            state={state}
            tickets={inState(state)}
            facts={facts}
            dragged={dragged}
            takes={dragged !== null && land(dragged, { state, index: 0 }) !== null}
            gap={gap?.state === state ? gap.index : null}
            onDrag={setDragged}
            onOver={(index) => setGap(index === null ? null : { state, index })}
            onDrop={() => void drop()}
          />
        ))}
      </div>
      {asking && (
        <ActionDialog ticket={asking.ticket} offer={asking.offer} onClose={() => setAsking(null)} />
      )}
    </>
  );
}

function Column({
  state,
  tickets,
  facts,
  dragged,
  takes,
  gap,
  onDrag,
  onOver,
  onDrop,
}: {
  state: TicketState;
  tickets: Ticket[];
  facts: Facts;
  dragged: Ticket | null;
  /** Whether the dragged card can be dropped here. */
  takes: boolean;
  gap: number | null;
  onDrag: (ticket: Ticket | null) => void;
  onOver: (index: number | null) => void;
  onDrop: () => void;
}) {
  const list = useRef<HTMLUListElement>(null);
  // Only the queue has an order that somebody chose.
  const ordered = state === "ready";
  const indexAt = (y: number) => {
    const cards = [...(list.current?.children ?? [])].map((one) => one.getBoundingClientRect());
    const index = cards.findIndex((card) => y < card.top + card.height / 2);
    return index < 0 ? tickets.length : index;
  };
  const look = dragged && (takes ? "takes" : dragged.state === state ? "" : "refuses");

  return (
    <section
      class={["column", look, gap !== null && !ordered && "over"].filter(Boolean).join(" ")}
      aria-label={stateNames[state]}
      onDragOver={(event) => {
        if (!takes) return;
        event.preventDefault();
        onOver(ordered ? indexAt(event.clientY) : 0);
      }}
      onDragLeave={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) onOver(null);
      }}
      onDrop={(event) => {
        event.preventDefault();
        onDrop();
      }}
    >
      <h2>
        {stateNames[state]} <span class="quiet">{tickets.length}</span>
      </h2>
      <ul ref={list} class={ordered && gap === tickets.length ? "gap-last" : undefined}>
        {tickets.map((ticket, index) => (
          <Card
            key={ticketKey(ticket.worksite, ticket.number)}
            ticket={ticket}
            facts={facts}
            above={
              tickets.slice(0, index).findLast((one) => one.worksite === ticket.worksite)?.rank
            }
            below={tickets.slice(index + 1).find((one) => one.worksite === ticket.worksite)?.rank}
            isDragged={ticket === dragged}
            hasGap={ordered && gap === index}
            onDrag={onDrag}
          />
        ))}
      </ul>
    </section>
  );
}

function Card({
  ticket,
  facts: { board, open, inEvery },
  above,
  below,
  isDragged,
  hasGap,
  onDrag,
}: {
  ticket: Ticket;
  facts: Facts;
  /** The ranks of its neighbours on this board, which may hide some in between. */
  above: number | null | undefined;
  below: number | null | undefined;
  isDragged: boolean;
  /** The dragged card would land before it. */
  hasGap: boolean;
  onDrag: (ticket: Ticket | null) => void;
}) {
  const { worksite, number, rank, open_waits: waits, children } = ticket;
  const isOpen = open?.worksite === worksite && open.number === number;
  const looks = ["card", isOpen && "open", isDragged && "dragged", hasGap && "gap"];

  return (
    <li
      class={looks.filter(Boolean).join(" ")}
      draggable={ticket.state !== "closed"}
      onDragStart={(event) => {
        event.dataTransfer?.setData("text/plain", `#${number} ${ticket.title}`);
        if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
        // A change to the page while the drag begins would end it.
        setTimeout(() => onDrag(ticket));
      }}
      onDragEnd={() => onDrag(null)}
    >
      <p class="card-head">
        {inEvery && <WorksiteMark worksite={worksite} size="small" />}
        <span class="card-number">#{number}</span>
      </p>
      <a
        class="card-open"
        href={hrefTo({ view: "ticket", worksite, number })}
        aria-current={isOpen ? "true" : undefined}
        draggable={false}
      >
        <span class="hidden">#{number}</span> {ticket.title}
      </a>
      <p class="card-facts">
        <Labels labels={ticket.labels} />
        {ticket.parent !== null && board.under === null && <span>under #{ticket.parent}</span>}
        {ticket.holder && <span>{personName(ticket.holder)}</span>}
        {ticket.closed_as && <span>{reasonNames[ticket.closed_as]}</span>}
        {waits.length > 0 && (
          <span>waits for {waits.map((waited) => `#${waited}`).join(", ")}</span>
        )}
      </p>
      {children.all > 0 && (
        <a
          class="card-under"
          href={hrefTo({ ...board, worksite, under: number, closed: true })}
          aria-label={`Open the tickets under #${number}`}
          draggable={false}
        >
          <Progress {...children} /> <span aria-hidden="true">›</span>
        </a>
      )}
      {ticket.state === "new" && (
        <QuickMoves ticket={ticket} moves={[["Make ready", { action: "promote" }]]} />
      )}
      {rank !== null && (
        <QuickMoves
          ticket={ticket}
          moves={[
            ...(above ? [["Up", { action: "rerank", rank: above }] as Move] : []),
            ...(below ? [["Down", { action: "rerank", rank: below }] as Move] : []),
          ]}
        />
      )}
    </li>
  );
}

type Move = [name: string, action: ActOnTicket];

/** The same moves as buttons, for a phone and for the keyboard, which cannot drag. */
function QuickMoves({ ticket, moves }: { ticket: Ticket; moves: Move[] }) {
  const { worksite, number } = ticket;
  return (
    <div class="card-moves">
      {moves.map(([name, action]) => (
        <ActionButton
          key={name}
          name={name}
          label={`${name}: #${number}`}
          look="button small"
          action={async () => {
            await api.act(worksite, number, action);
            ticketsMoved(worksite);
          }}
        />
      ))}
    </div>
  );
}
