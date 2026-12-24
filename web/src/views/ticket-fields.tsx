import { Field } from "../ui/Dialog";
import { readNumbers } from "../words";

export interface TicketText {
  title: string;
  body: string;
  labels: string;
  waits: string;
  parent: string;
}

export function readParent(text: string): number | null {
  const numbers = readNumbers(text);
  if (numbers.length > 1) throw new Error("A ticket stands under one other at most.");
  return numbers[0] ?? null;
}

export function TicketFields({
  fields,
  change,
}: {
  fields: TicketText;
  change: (changed: Partial<TicketText>) => void;
}) {
  return (
    <>
      <Field label="Title">
        <input
          required
          maxLength={120}
          autocomplete="off"
          value={fields.title}
          onInput={(event) => change({ title: event.currentTarget.value })}
        />
      </Field>
      <Field label="Text" hint="Markdown works, and #12 leads to that ticket.">
        <textarea
          required
          rows={6}
          value={fields.body}
          onInput={(event) => change({ body: event.currentTarget.value })}
        />
      </Field>
      <Field label="Labels" hint="Separated by commas.">
        <input
          autocomplete="off"
          autocapitalize="off"
          value={fields.labels}
          onInput={(event) => change({ labels: event.currentTarget.value })}
        />
      </Field>
      <div class="field-pair">
        <Field label="Waits for" hint="Ticket numbers.">
          <input
            autocomplete="off"
            value={fields.waits}
            onInput={(event) => change({ waits: event.currentTarget.value })}
          />
        </Field>
        <Field label="Under" hint="One ticket number.">
          <input
            autocomplete="off"
            value={fields.parent}
            onInput={(event) => change({ parent: event.currentTarget.value })}
          />
        </Field>
      </div>
    </>
  );
}
