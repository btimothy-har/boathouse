import { useEffect, useRef, useState } from "preact/hooks";
import { api, queries, ticketsMoved, useQuery } from "../data";
import { Markdown, safeHref } from "../markdown";
import { Fact, Labels, StateBadge, TicketLink, Time } from "../ui/bits";
import { ActionButton } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import { Page } from "../ui/Shell";
import type { Link, PlaceKey, TicketDetail, TicketNumber, TicketRef } from "../wire";
import { fullTime, offersFor, personName, reasonNames, type TicketOffer } from "../words";
import { PostComposer, Posts } from "./Conversation";
import { ActionDialog, AssignDialog, EditDialog } from "./ticket-dialogs";

export function TicketPage({
  place,
  number,
  back,
}: {
  place: PlaceKey;
  number: TicketNumber;
  /** Where the back button of a phone goes. */
  back: string;
}) {
  const answer = useQuery(queries.ticket(place, number));
  const body = useRef<HTMLDivElement>(null);
  const [posted, setPosted] = useState(0);
  const title = answer.data?.title;

  // A post of one's own comes into view once the page holds it.
  useEffect(() => {
    if (posted === 0 || !body.current) return;
    const page = body.current;
    const down = () => page.lastElementChild?.scrollIntoView({ block: "end" });
    const watch = new MutationObserver(down);
    watch.observe(page, { childList: true, subtree: true });
    const timer = setTimeout(() => watch.disconnect(), 2000);
    return () => {
      clearTimeout(timer);
      watch.disconnect();
    };
  }, [posted]);

  return (
    <Page
      title={title ? `#${number} ${title}` : `#${number}`}
      back={back}
      foot={
        answer.data && (
          <PostComposer
            id={answer.data.conversation_id}
            label={`Write in #${number}`}
            mentions={place}
            onPosted={() => setPosted((count) => count + 1)}
          />
        )
      }
    >
      <Loaded answer={answer}>
        {(ticket) => (
          <div class="ticket" ref={body}>
            <Facts ticket={ticket} />
            <div class="ticket-main">
              <Markdown text={ticket.body} place={place} />
              <Posts id={ticket.conversation_id} />
            </div>
          </div>
        )}
      </Loaded>
    </Page>
  );
}

function Facts({ ticket }: { ticket: TicketDetail }) {
  const { place, number } = ticket;
  const [open, setOpen] = useState<TicketOffer | "edit" | "assign" | null>(null);

  return (
    <aside class="ticket-facts" aria-label="About this ticket">
      <p class="ticket-state">
        <StateBadge state={ticket.state} />
        {ticket.closed_as && <span>{reasonNames[ticket.closed_as]}</span>}
        {ticket.rank !== null && <span>number {ticket.rank} in the queue</span>}
        <Labels labels={ticket.labels} />
      </p>
      <div class="buttons">
        {offersFor(ticket).map((offer) => (
          <button key={offer.action} type="button" class="button" onClick={() => setOpen(offer)}>
            {offer.name}
          </button>
        ))}
        {ticket.state !== "new" && ticket.state !== "closed" && (
          <button type="button" class="button" onClick={() => setOpen("assign")}>
            Assign
          </button>
        )}
        <button type="button" class="button" onClick={() => setOpen("edit")}>
          Edit
        </button>
      </div>
      <details class="ticket-more" open={matchMedia("(min-width: 48rem)").matches}>
        <summary>Details</summary>
        <dl>
          {ticket.holder && (
            <Fact name="Held by">
              {personName(ticket.holder)}
              {ticket.held_since !== null && (
                <>
                  {" since "}
                  <Time at={ticket.held_since}>{fullTime(ticket.held_since)}</Time>
                </>
              )}
            </Fact>
          )}
          {ticket.assigned_to && (
            <Fact name="Assigned to">
              {ticket.assigned_to.name}{" "}
              <ActionButton
                name="Take it back"
                look="link"
                action={async () => {
                  await api.withdraw(place, number);
                  ticketsMoved(place);
                }}
              />
            </Fact>
          )}
          {ticket.done_by && <Fact name="Finished by">{personName(ticket.done_by)}</Fact>}
          <Fact name="Filed by">
            {personName(ticket.filed_by)} on{" "}
            <Time at={ticket.created_at}>{fullTime(ticket.created_at)}</Time>
          </Fact>
          {ticket.parent_ticket && (
            <Fact name="Under">
              <Refs place={place} tickets={[ticket.parent_ticket]} />
            </Fact>
          )}
          {ticket.child_tickets.length > 0 && (
            <Fact name="Under it">
              <Refs place={place} tickets={ticket.child_tickets} />
            </Fact>
          )}
          {ticket.waits_for.length > 0 && (
            <Fact name="Waits for">
              <Refs place={place} tickets={ticket.waits_for} />
            </Fact>
          )}
          {ticket.links.length > 0 && (
            <Fact name="Branches and pull requests">
              <ul>
                {ticket.links.map((link) => (
                  <li key={`${link.kind} ${link.at} ${link.value}`}>
                    <LinkValue link={link} />
                  </li>
                ))}
              </ul>
            </Fact>
          )}
        </dl>
      </details>
      {open === "edit" && <EditDialog ticket={ticket} onClose={() => setOpen(null)} />}
      {open === "assign" && <AssignDialog ticket={ticket} onClose={() => setOpen(null)} />}
      {open && open !== "edit" && open !== "assign" && (
        <ActionDialog ticket={ticket} offer={open} onClose={() => setOpen(null)} />
      )}
    </aside>
  );
}

const Refs = ({ place, tickets }: { place: PlaceKey; tickets: TicketRef[] }) => (
  <ul>
    {tickets.map((ticket) => (
      <li key={ticket.number}>
        <TicketLink place={place} ticket={ticket} /> <StateBadge state={ticket.state} />
      </li>
    ))}
  </ul>
);

function LinkValue({ link }: { link: Link }) {
  const href = safeHref(link.value);
  if (!href) return <code>{link.value}</code>;
  return (
    <a href={href} target="_blank" rel="noopener noreferrer">
      {link.value}
    </a>
  );
}
