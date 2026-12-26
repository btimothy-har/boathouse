import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import { type Answer, saveSettings } from "../data";
import { Field, FormDialog } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import type { EnginesResponse, SettingsResponse, WorksiteKey, WorksitesResponse } from "../wire";
import { AreaFields } from "./AreaFields";
import { AREAS, areaInWords, type Chosen, giveUp, isApart, ownInWords } from "./areas";

export interface NamedWorksite {
  key: WorksiteKey;
  label: string;
}

const NO_COPIES = { folder: null, only: null };

/** Every worksite, also one that only the file names: Hopper may not have it, or not yet. */
export function worksitesOf(
  { worksite_engines, worksite_models, copies, setup }: SettingsResponse,
  known: WorksitesResponse | undefined,
): NamedWorksite[] {
  const named = new Map((known?.worksites ?? []).map(({ key, label }) => [key, label]));
  for (const map of [worksite_engines, worksite_models, copies, setup]) {
    for (const key of Object.keys(map)) if (!named.has(key)) named.set(key, key);
  }
  return [...named].map(([key, label]) => ({ key, label }));
}

/** What each worksite has of its own. */
export function WorksiteList({
  settings,
  engines,
  worksites,
  onOpen,
}: {
  settings: SettingsResponse;
  /** Adds the choices once they have answered. Nothing that is set waits for it. */
  engines: Answer<EnginesResponse>;
  worksites: NamedWorksite[];
  onOpen: (worksite: NamedWorksite) => void;
}) {
  return (
    <section class="settings-group" aria-labelledby="settings-worksites">
      <h2 id="settings-worksites">Worksites</h2>
      <p class="quiet">Each works as set for all, but for what it has of its own.</p>
      {!engines.data && <Loaded answer={engines}>{() => null}</Loaded>}
      {worksites.length === 0 && <p class="quiet">There is no worksite yet.</p>}
      {worksites.map((one) => (
        <section key={one.key} class="settings-worksite" aria-label={one.label}>
          <h3>{one.label}</h3>
          {one.label !== one.key && <p class="quiet">{one.key}</p>}
          <WorksiteFacts settings={settings} worksite={one.key} engines={engines.data} />
          <button
            type="button"
            class="button small"
            aria-label={`Change ${one.label}`}
            disabled={settings.problem !== null}
            onClick={() => onOpen(one)}
          >
            Change
          </button>
        </section>
      ))}
    </section>
  );
}

function WorksiteFacts({
  settings,
  worksite,
  engines,
}: {
  settings: SettingsResponse;
  worksite: WorksiteKey;
  engines: EnginesResponse | undefined;
}) {
  const { folder, only } = settings.copies[worksite] ?? NO_COPIES;
  const setup = settings.setup[worksite];
  const facts: [string, ComponentChildren][] = ownInWords(
    settings,
    worksite,
    settings.known_engines[0] ?? "",
    engines?.engines,
  );
  if (folder) facts.push(["Working copies in", <code>{folder}</code>]);
  if (only) facts.push(["They have only", ["the worksite's own folder", ...only].join(", ")]);
  if (setup) facts.push(["Set up with", <code>{setup}</code>]);
  if (facts.length === 0) return <p>The same as everywhere.</p>;
  return (
    <dl class="facts">
      {facts.map(([name, value]) => (
        <div key={name}>
          <dt>{name}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}

const readLines = (text: string) =>
  text
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);

export function WorksiteDialog({
  worksite: { key, label },
  settings: now,
  engines,
  onClose,
  onSaved,
}: {
  worksite: NamedWorksite;
  settings: SettingsResponse;
  engines: Answer<EnginesResponse>;
  onClose: () => void;
  /** With the versions of the file before and after. */
  onSaved: (from: string, to: string) => void;
}) {
  // What the person looks at while they choose. A newer file is seen by opening this again.
  const [settings] = useState(now);
  const [set, setSet] = useState<Chosen>(settings);
  const copies = settings.copies[key] ?? NO_COPIES;
  const [folder, setFolder] = useState(copies.folder ?? "");
  const [some, setSome] = useState(copies.only !== null);
  const [only, setOnly] = useState((copies.only ?? []).join("\n"));

  return (
    <FormDialog
      title={label}
      submit="Save"
      onClose={onClose}
      onSubmit={async () => {
        const version = await saveSettings({
          version: settings.version,
          worksite_engines: set.worksite_engines,
          worksite_models: set.worksite_models,
          copies: {
            ...settings.copies,
            [key]: { folder: folder.trim() || null, only: some ? readLines(only) : null },
          },
        });
        onSaved(settings.version, version);
      }}
    >
      {!engines.data && <Loaded answer={engines}>{() => null}</Loaded>}
      <WorksiteAreas
        worksite={key}
        set={set}
        names={settings.known_engines}
        engines={engines.data}
        onChange={setSet}
      />
      <Field
        label="Folder for working copies"
        hint="A full path on the machine that Hopper runs on. Empty keeps them with Hopper's own files."
      >
        <input
          value={folder}
          autocomplete="off"
          autocapitalize="off"
          spellcheck={false}
          onInput={(event) => setFolder(event.currentTarget.value)}
        />
      </Field>
      <label class="check">
        <input
          type="checkbox"
          checked={some}
          onChange={(event) => setSome(event.currentTarget.checked)}
        />
        Working copies have only some folders
      </label>
      {some && (
        <Field
          label="Folders besides the worksite's own"
          hint="One on each line, by its path in the repository, such as libs/shared."
        >
          <textarea
            rows={3}
            value={only}
            autocapitalize="off"
            spellcheck={false}
            onInput={(event) => setOnly(event.currentTarget.value)}
          />
        </Field>
      )}
      <p class="quiet">
        This counts for new agents, and models the next time an agent starts. A working copy that is
        there stays as it is.
      </p>
    </FormDialog>
  );
}

/** Each area as a sentence, or with its pickers where the worksite is different. */
function WorksiteAreas({
  worksite,
  set,
  names,
  engines,
  onChange,
}: {
  worksite: WorksiteKey;
  set: Chosen;
  names: string[];
  engines: EnginesResponse | undefined;
  onChange: (set: Chosen) => void;
}) {
  const first = names[0] ?? "";
  const [open, setOpen] = useState(() =>
    AREAS.filter((area) => isApart(set, worksite, area, first)).map(({ name }) => name),
  );
  return (
    <>
      {AREAS.map((area) => (
        <section key={area.name} class="area" aria-label={area.title}>
          <h3>{area.title}</h3>
          {open.includes(area.name) ? (
            <>
              <AreaFields
                area={area}
                set={set}
                worksite={worksite}
                names={names}
                engines={engines}
                onChange={onChange}
              />
              <button
                type="button"
                class="link"
                onClick={() => {
                  onChange(giveUp(set, worksite, area, first));
                  setOpen((held) => held.filter((name) => name !== area.name));
                }}
              >
                Use the same as everywhere
              </button>
            </>
          ) : (
            <>
              <p>As everywhere: {areaInWords(set, null, area, first, engines?.engines)}</p>
              <button
                type="button"
                class="button small"
                aria-label={`Make it different here: ${area.title}`}
                onClick={() => setOpen((held) => [...held, area.name])}
              >
                Make it different here
              </button>
            </>
          )}
        </section>
      ))}
    </>
  );
}
