import { useState } from "preact/hooks";
import { api, cache, mayBeLost, queries, ticketsMoved, useQuery } from "../data";
import { useDraft, useDraftFields } from "../drafts";
import { Field, FormDialog } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import type { ActOnTicket, CloseReason, JobId, Ticket, TicketDetail } from "../wire";
import {
  type ActionName,
  readLabels,
  readNumbers,
  reasonNames,
  seenHolder,
  type TicketOffer,
} from "../words";
import { readParent, TicketFields } from "./ticket-fields";

const TAKES_RANK: readonly ActionName[] = ["promote", "rerank", "release", "return"];

const rankHints: Partial<Record<ActionName, string>> = {
  promote: "1 is the top. The top when left empty.",
  rerank: "1 is the top.",
  release: "1 is the top. Where it stood before when left empty.",
  return: "1 is the top. Where it stood before when left empty.",
};

export function ActionDialog({
  ticket,
  offer,
  onClose,
}: {
  ticket: Pick<Ticket, "worksite" | "number" | "conversation_id">;
  offer: TicketOffer;
  onClose: () => void;
}) {
  const { worksite, number } = ticket;
  const { action, needsText } = offer;
  const [words, setWords] = useDraft(`act:${worksite}:${number}`);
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
      await mayBeLost(
        api.act(worksite, number, { ...named, text: words.text, pull: pull || null }),
        "Check the ticket",
      );
    } finally {
      ticketsMoved(worksite);
    }
    setWords({ text: "" });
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

const ASSIGNMENT = { job: "", text: "" };

export function AssignDialog({ ticket, onClose }: { ticket: TicketDetail; onClose: () => void }) {
  const { worksite, number } = ticket;
  const agents = useQuery(queries.agents({ worksite }));
  const form = useDraftFields(`assign:${worksite}:${number}`, ASSIGNMENT);
  const { job, text } = form.fields;
  // Whoever held it when this was opened. If that changed since, the person should hear of it first.
  const [seen] = useState(() => seenHolder(ticket.holder));

  async function submit() {
    // Doing it again is safe: with words the key says that it is the same, and without them nothing changes.
    const answer = await api.assign(worksite, number, {
      job_id: job as JobId,
      text: text || null,
      seen_holder: seen,
      key: form.takeKey(),
    });
    ticketsMoved(worksite);
    if (!answer.assigned) {
      throw new Error("Somebody else holds this ticket now. Look at it again, then decide.");
    }
    form.clear();
  }

  return (
    <FormDialog title={`Assign: #${number}`} submit="Assign" onSubmit={submit} onClose={onClose}>
      <Loaded answer={agents}>
        {(held) => {
          const jobs = held.agents.flatMap(({ person, state }) =>
            person.kind === "operator" && state !== "closed" ? [person.job] : [],
          );
          if (jobs.length === 0)
            return <p>There is no open job here. Ask the Foreman in a channel to open one.</p>;
          return (
            <Field label="Job">
              <select
                required
                value={job}
                onChange={(event) => form.change({ job: event.currentTarget.value })}
              >
                <option value="">Choose one</option>
                {jobs.map(({ id, name }) => (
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
          value={text}
          onInput={(event) => form.change({ text: event.currentTarget.value })}
        />
      </Field>
    </FormDialog>
  );
}

export function EditDialog({ ticket, onClose }: { ticket: TicketDetail; onClose: () => void }) {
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
        await api.editTicket(ticket.worksite, ticket.number, {
          ...(fields.title !== before.title && { title: fields.title }),
          ...(fields.body !== before.body && { body: fields.body }),
          ...(fields.labels !== before.labels && { labels: readLabels(fields.labels) }),
          ...(fields.waits !== before.waits && { waits_for: readNumbers(fields.waits) }),
          ...(fields.parent !== before.parent && { parent: readParent(fields.parent) }),
        });
        ticketsMoved(ticket.worksite);
      }}
    >
      <TicketFields
        fields={fields}
        change={(changed) => setFields((now) => ({ ...now, ...changed }))}
      />
    </FormDialog>
  );
}
