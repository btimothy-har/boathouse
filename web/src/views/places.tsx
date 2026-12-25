import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import { type Answer, api, cache, queries, useQuery } from "../data";
import { Field, FormDialog } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import type { Place } from "../wire";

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

export function AddPlaceDialog({ onClose }: { onClose: () => void }) {
  const [key, setKey] = useState("");
  const [label, setLabel] = useState("");
  return (
    <FormDialog
      title="Add a place"
      submit="Add"
      onClose={onClose}
      onSubmit={async () => {
        await api.addPlace({ key: key.trim(), label: label.trim() || null });
        cache.again(queries.places().path);
        cache.again(queries.conversations().path);
      }}
    >
      <Field label="Folder" hint="The full path on the machine that Boathouse runs on.">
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
