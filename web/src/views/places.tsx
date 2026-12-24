import { useState } from "preact/hooks";
import { api, cache, queries } from "../data";
import { Field, FormDialog } from "../ui/Dialog";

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
