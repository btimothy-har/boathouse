import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import { type Answer, api, cache, queries, useQuery } from "../data";
import { Field, FormDialog } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import type { Place, PlaceKey } from "../wire";

/** Something from every place, in a group for each. */
export function ByPlace<T>({
  answer,
  none,
  children,
}: {
  answer: Answer<T>;
  /** What to say while there is no place. */
  none: string;
  children: (place: Place, data: T) => ComponentChildren;
}) {
  const places = useQuery(queries.places());
  return (
    <Loaded answer={places}>
      {(held) => (
        <Loaded answer={answer}>
          {(data) => (
            <>
              {held.places.length === 0 && <p class="quiet">{none}</p>}
              {held.places.map((place) => children(place, data))}
            </>
          )}
        </Loaded>
      )}
    </Loaded>
  );
}

const HUES = 6;

/** The mark of a worksite and its name, the same wherever it is shown. */
export function Worksite({ place, size = "" }: { place: PlaceKey; size?: "" | "small" | "large" }) {
  const places = useQuery(queries.places()).data?.places ?? [];
  // By its position, so that the first few never look alike. A new one comes last and changes no other.
  const index = places.findIndex((one) => one.key === place);
  const label = places[index]?.label;
  if (!label) return null;
  return (
    <span class={`worksite ${size}`} title={place}>
      <span class={`worksite-tile hue-${index % HUES}`} aria-hidden="true">
        {label.charAt(0).toUpperCase()}
      </span>
      <span class="worksite-name">{label}</span>
    </span>
  );
}

export function AddPlaceDialog({ onClose }: { onClose: () => void }) {
  const [key, setKey] = useState("");
  const [label, setLabel] = useState("");
  return (
    <FormDialog
      title="Add a worksite"
      submit="Add"
      onClose={onClose}
      onSubmit={async () => {
        await api.addPlace({ key: key.trim(), label: label.trim() || null });
        cache.again(queries.places().path);
        cache.again(queries.conversations().path);
      }}
    >
      <p>
        A worksite is a repository, or a folder in one. It has its own tickets, channels and
        Foreman, which comes online with your first message.
      </p>
      <Field label="Folder" hint="The full path on the machine that Hopper runs on.">
        <input
          required
          value={key}
          autocomplete="off"
          autocapitalize="off"
          spellcheck={false}
          onInput={(event) => setKey(event.currentTarget.value)}
        />
      </Field>
      <Field label="Name" hint="The folder's own name when left empty.">
        <input
          value={label}
          autocomplete="off"
          onInput={(event) => setLabel(event.currentTarget.value)}
        />
      </Field>
    </FormDialog>
  );
}
