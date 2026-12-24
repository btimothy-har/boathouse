import { api, queries, ticketsMoved, useQuery } from "../data";
import { useDraftFields } from "../drafts";
import { go, hrefTo } from "../route";
import { Failure, Field, useSending } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import { Page } from "../ui/Shell";
import type { PlaceKey, PlacesResponse } from "../wire";
import { readLabels, readNumbers } from "../words";
import { readParent, TicketFields } from "./ticket-fields";

const EMPTY = { place: "", title: "", body: "", labels: "", waits: "", parent: "" };

export function FileTicketView({ place }: { place: PlaceKey | null }) {
  const places = useQuery(queries.places());
  return (
    <Page title="File a ticket" back={hrefTo({ view: "board", place, label: null, closed: false })}>
      <Loaded answer={places}>{(held) => <Form places={held} from={place} />}</Loaded>
    </Page>
  );
}

function Form({ places: { places }, from }: { places: PlacesResponse; from: PlaceKey | null }) {
  const draft = useDraftFields("ticket", EMPTY);
  const { fields, change } = draft;
  const known = (key: string | null) => places.find((place) => place.key === key)?.key;
  const place = known(fields.place) ?? known(from) ?? places[0]?.key ?? "";

  const filing = useSending(async () => {
    const ticket = {
      place,
      title: fields.title,
      body: fields.body,
      labels: readLabels(fields.labels),
      waits_for: readNumbers(fields.waits),
      parent: readParent(fields.parent),
    };
    const { number } = await api.fileTicket({ ...ticket, key: draft.takeKey({ place }) });
    draft.clear();
    ticketsMoved(place);
    go({ view: "ticket", place, number });
  });

  return (
    <form
      class="form"
      onSubmit={(event) => {
        event.preventDefault();
        void filing.send();
      }}
    >
      <Field label="Place">
        <select value={place} onChange={(event) => change({ place: event.currentTarget.value })}>
          {places.map((one) => (
            <option key={one.key} value={one.key}>
              {one.label}
            </option>
          ))}
        </select>
      </Field>
      <TicketFields fields={fields} change={change} />
      <Failure message={filing.failure} />
      <div class="buttons">
        <button type="submit" class="button strong" disabled={filing.sending}>
          File it
        </button>
      </div>
    </form>
  );
}
