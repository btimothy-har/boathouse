import { useState } from "preact/hooks";
import { api, queries, ticketsMoved, useQuery } from "../data";
import { Markdown, safeHref } from "../markdown";
import { BOARD, hrefTo, type OpenTicket } from "../route";
import { Fact, Labels, Progress, StateBadge, TicketLink, Time } from "../ui/bits";
import { ActionButton } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import { Page } from "../ui/Shell";
import type { Link, TicketDetail, TicketNumber, TicketRef, WorksiteKey } from "../wire";
import { fullTime, offersFor, personName, reasonNames, type TicketOffer } from "../words";
import { Comment, Posts } from "./Conversation";
import { ActionDialog, AssignDialog, EditDialog } from "./ticket-dialogs";

/** A ticket beside the board or a channel. On a phone it takes the whole screen. */
export const TicketBeside = ({ ticket, back }: { ticket: OpenTicket; back: string }) => (
  <div class="beside">
    <TicketPage key={`${ticket.number} ${ticket.worksite}`} {...ticket} back={back} />
  </div>
);

function TicketPage({
  worksite,
  number,
  back,
}: {
  worksite: WorksiteKey;
  number: TicketNumber;
  /** The same page without it. */
  back: string;
}) {
  const answer = useQuery(queries.ticket(worksite, number));
  const title = answer.data?.title;

  return (
    <Page
      title={title ? `#${number} ${title}` : `#${number}`}
      back={back}
      tools={
        <a class="page-close" href={back} aria-label="Close the ticket">
          ×
        </a>
      }
    >
      <Loaded answer={answer}>
        {(ticket) => (
          <>
            <Facts ticket={ticket} />
            <div class="ticket-main">
              <Markdown text={ticket.body} worksite={worksite} />
              <Posts id={ticket.conversation_id} />
              <Comment key={ticket.conversation_id} id={ticket.conversation_id} />
            </div>
          </>
        )}
      </Loaded>
    </Page>
  );
}

function Facts({ ticket }: { ticket: TicketDetail }) {
  const { worksite, number } = ticket;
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
      {ticket.child_tickets.length > 0 && <Children ticket={ticket} />}
      <details class="ticket-more">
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
                  await api.withdraw(worksite, number);
                  ticketsMoved(worksite);
                }}
              />
            </Fact>
          )}
          <Fact name="Filed by">{personName(ticket.filed_by)}</Fact>
          <Fact name="Filed on">
            <Time at={ticket.created_at}>{fullTime(ticket.created_at)}</Time>
          </Fact>
          {ticket.parent_ticket && (
            <Fact name="Parent">
              <Refs worksite={worksite} tickets={[ticket.parent_ticket]} />
            </Fact>
          )}
          {ticket.waits_for.length > 0 && (
            <Fact name="Waits for">
              <Refs worksite={worksite} tickets={ticket.waits_for} />
            </Fact>
          )}
          {ticket.links.length > 0 && (
            <Fact name="Links">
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

function Children({ ticket }: { ticket: TicketDetail }) {
  const { worksite, number, children } = ticket;
  return (
    <section class="children" aria-label="Tickets under it">
      <Progress {...children} />
      <Refs worksite={worksite} tickets={ticket.child_tickets} />
      <a href={hrefTo({ ...BOARD, worksite, under: number, closed: true })}>Show them on a board</a>
    </section>
  );
}

const Refs = ({ worksite, tickets }: { worksite: WorksiteKey; tickets: TicketRef[] }) => (
  <ul>
    {tickets.map((ticket) => (
      <li key={ticket.number}>
        <TicketLink worksite={worksite} ticket={ticket} /> <StateBadge state={ticket.state} />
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
