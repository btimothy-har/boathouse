import type { ComponentChildren } from "preact";
import { useEffect, useRef, useState } from "preact/hooks";
import { api, cache, isUnreachable, queries, ticketsMoved, useQuery } from "../data";
import { useDraft } from "../drafts";
import { Markdown, safeHref } from "../markdown";
import { hrefTo } from "../route";
import { Labels, StateBadge, Time } from "../ui/bits";
import { Failure, Field, FormDialog, useSending } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import { Page } from "../ui/Shell";
import type {
  ActOnTicket,
  AssignResponse,
  BoatId,
  CloseReason,
  Link,
  PlaceKey,
  TicketDetail,
  TicketNumber,
  TicketRef,
} from "../wire";
import {
  type ActionName,
  fullTime,
  type Offer,
  offersFor,
  personName,
  readLabels,
  readNumbers,
  reasonNames,
  seenHolder,
} from "../words";
import { PostComposer, Posts } from "./Conversation";
import { readParent, TicketFields } from "./ticket-fields";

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

  useEffect(() => {
    document.title = `#${number}${title ? ` ${title}` : ""} · Boathouse`;
  }, [number, title]);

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
            mentions={{ place, where: "ticket" }}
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
  const [open, setOpen] = useState<Offer | "edit" | "assign" | null>(null);
  const withdrawing = useSending(async () => {
    await api.withdraw(place, number);
    ticketsMoved(place);
  });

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
              <button
                type="button"
                class="link"
                disabled={withdrawing.sending}
                onClick={() => void withdrawing.send()}
              >
                Take it back
              </button>
              <Failure message={withdrawing.failure} />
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

const Fact = ({ name, children }: { name: string; children: ComponentChildren }) => (
  <div>
    <dt>{name}</dt>
    <dd>{children}</dd>
  </div>
);

const Refs = ({ place, tickets }: { place: PlaceKey; tickets: TicketRef[] }) => (
  <ul>
    {tickets.map((ticket) => (
      <li key={ticket.number}>
        <a href={hrefTo({ view: "ticket", place, number: ticket.number })}>
          #{ticket.number} {ticket.title}
        </a>{" "}
        <StateBadge state={ticket.state} />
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

const TAKES_RANK: readonly ActionName[] = ["promote", "rerank", "release", "return"];

const rankHints: Partial<Record<ActionName, string>> = {
  promote: "1 is the top. The top when left empty.",
  rerank: "1 is the top.",
  release: "1 is the top. Where it stood before when left empty.",
  return: "1 is the top. Where it stood before when left empty.",
};

function ActionDialog({
  ticket,
  offer,
  onClose,
}: {
  ticket: TicketDetail;
  offer: Offer;
  onClose: () => void;
}) {
  const { place, number } = ticket;
  const { action, needsText } = offer;
  const [words, setWords] = useDraft(`act:${place}:${number}`);
  const [rank, setRank] = useState("");
  const [reason, setReason] = useState<CloseReason>("completed");
  const [pull, setPull] = useState("");

  async function submit() {
    const at = rank === "" ? null : Number(rank);
    let named: ActOnTicket;
    if (action === "close") named = { action, reason };
    else if (action === "rerank") named = { action, rank: Number(rank) };
    else if (action === "promote" || action === "release" || action === "return") {
      named = { action, rank: at };
    } else named = { action };
    try {
      await api.act(place, number, { ...named, text: words.text, pull: pull || null });
    } catch (error) {
      if (!isUnreachable(error)) throw error;
      // It may have happened all the same. Doing it blindly again could do something else.
      ticketsMoved(place);
      throw new Error(
        "The answer got lost, so this may have happened or not. Check the ticket before you try again.",
      );
    }
    setWords({ text: "" });
    ticketsMoved(place);
    cache.again(queries.posts(ticket.conversation_id).path);
  }

  return (
    <FormDialog
      title={`${offer.name}: #${number}`}
      submit={offer.name}
      onSubmit={submit}
      onClose={onClose}
    >
      {action === "close" && (
        <Field label="Reason">
          <select
            value={reason}
            onChange={(event) => setReason(event.currentTarget.value as CloseReason)}
          >
            {Object.entries(reasonNames).map(([key, name]) => (
              <option key={key} value={key}>
                {name}
              </option>
            ))}
          </select>
        </Field>
      )}
      {TAKES_RANK.includes(action) && (
        <Field label="Position in the queue" hint={rankHints[action]}>
          <input
            type="number"
            inputMode="numeric"
            min={1}
            required={action === "rerank"}
            value={rank}
            onInput={(event) => setRank(event.currentTarget.value)}
          />
        </Field>
      )}
      <Field label={needsText ? "What to say" : "What to say, if anything"}>
        <textarea
          rows={3}
          required={needsText}
          value={words.text}
          onInput={(event) => setWords({ text: event.currentTarget.value })}
        />
      </Field>
      {(action === "finish" || action === "close") && (
        <Field label="Pull request, if there is one">
          <input
            autocomplete="off"
            autocapitalize="off"
            value={pull}
            onInput={(event) => setPull(event.currentTarget.value)}
          />
        </Field>
      )}
    </FormDialog>
  );
}

function AssignDialog({ ticket, onClose }: { ticket: TicketDetail; onClose: () => void }) {
  const { place, number } = ticket;
  const agents = useQuery(queries.agents({ place }));
  const [boat, setBoat] = useState("");
  const [words, setWords] = useDraft(`assign:${place}:${number}`);
  // Whoever held it when this was opened. If that changed since, the person should hear of it first.
  const [seen] = useState(() => seenHolder(ticket.holder));

  async function submit() {
    let answer: AssignResponse;
    try {
      answer = await api.assign(place, number, {
        boat_id: boat as BoatId,
        text: words.text || null,
        seen_holder: seen,
      });
    } catch (error) {
      if (!isUnreachable(error)) throw error;
      ticketsMoved(place);
      throw new Error(
        "The answer got lost, so this may have happened or not. Check the ticket before you try again.",
      );
    }
    ticketsMoved(place);
    if (!answer.assigned) {
      throw new Error("Somebody else holds this ticket now. Look at it again, then decide.");
    }
    setWords({ text: "" });
  }

  return (
    <FormDialog title={`Assign: #${number}`} submit="Assign" onSubmit={submit} onClose={onClose}>
      <Loaded answer={agents}>
        {(held) => {
          const boats = held.agents.flatMap(({ person, state }) =>
            person.kind === "skipper" && state !== "closed" ? [person.boat] : [],
          );
          if (boats.length === 0) return <p>There is no open boat here. Open one under Agents.</p>;
          return (
            <Field label="Boat">
              <select
                required
                value={boat}
                onChange={(event) => setBoat(event.currentTarget.value)}
              >
                <option value="">Choose one</option>
                {boats.map(({ id, name }) => (
                  <option key={id} value={id}>
                    {name}
                  </option>
                ))}
              </select>
            </Field>
          );
        }}
      </Loaded>
      <Field label="What to say, if anything">
        <textarea
          rows={3}
          value={words.text}
          onInput={(event) => setWords({ text: event.currentTarget.value })}
        />
      </Field>
    </FormDialog>
  );
}

function EditDialog({ ticket, onClose }: { ticket: TicketDetail; onClose: () => void }) {
  const [before] = useState(() => ({
    title: ticket.title,
    body: ticket.body,
    labels: ticket.labels.map((label) => label.name).join(", "),
    waits: ticket.waits_for.map((waited) => waited.number).join(", "),
    parent: ticket.parent === null ? "" : String(ticket.parent),
  }));
  const [fields, setFields] = useState(before);

  return (
    <FormDialog
      title={`Edit #${ticket.number}`}
      submit="Save"
      onClose={onClose}
      onSubmit={async () => {
        // Only what was changed here, so that somebody else's change to the rest stays.
        await api.editTicket(ticket.place, ticket.number, {
          ...(fields.title !== before.title && { title: fields.title }),
          ...(fields.body !== before.body && { body: fields.body }),
          ...(fields.labels !== before.labels && { labels: readLabels(fields.labels) }),
          ...(fields.waits !== before.waits && { waits_for: readNumbers(fields.waits) }),
          ...(fields.parent !== before.parent && { parent: readParent(fields.parent) }),
        });
        ticketsMoved(ticket.place);
      }}
    >
      <TicketFields
        fields={fields}
        change={(changed) => setFields((now) => ({ ...now, ...changed }))}
      />
    </FormDialog>
  );
}
