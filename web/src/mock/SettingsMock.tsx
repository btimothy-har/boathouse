import { useState } from "preact/hooks";
import { type Answer, isLate, queries, saveSettings, useQuery } from "../data";
import { ActionButton, Failure, Field, FormDialog, useSending } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import { Page } from "../ui/Shell";
import { EngineList } from "../views/Engines";
import { Notices, NUMBERS, type NumberName, OnlyInTheFile, SettingsView } from "../views/Settings";
import type { EditSettings, EnginesResponse, SettingsResponse, WorksiteKey } from "../wire";
import { AreaFields } from "./AreaFields";
import {
  AREAS,
  type Area,
  areaInWords,
  type Chosen,
  isApart,
  NOBODY,
  NOTHING,
  ownInWords,
  partsOf,
  weakCheck,
} from "./choices";
import { Look } from "./Look";
import "./mock.css";
import { STATES } from "./states";

type Named = { key: WorksiteKey; label: string };

/** The settings page organised by area. A bar above it changes the made-up settings, and shows today's page. */
export function SettingsMock() {
  const [today, setToday] = useState(false);
  const [round, setRound] = useState(0);
  const settings = useQuery(queries.settings());
  const put = async (state: (typeof STATES)[number][1]) => {
    if (!settings.data) return;
    await saveSettings({ version: settings.data.version, ...state });
    setRound((held) => held + 1);
  };
  return (
    <div class="mock">
      <div class="mock-bar">
        <strong>Mock</strong>
        {STATES.map(([name, state]) => (
          <ActionButton key={name} name={name} look="button small" action={() => put(state)} />
        ))}
        <button
          type="button"
          class="button small"
          aria-pressed={today}
          onClick={() => setToday((held) => !held)}
        >
          {today ? "Show the new page" : "Show today's page"}
        </button>
      </div>
      <div class="mock-page" key={round}>
        {today ? <SettingsView /> : <NewSettings />}
      </div>
    </div>
  );
}

function NewSettings() {
  const settings = useQuery(queries.settings());
  const engines = useQuery(queries.engines());
  const worksites = useQuery(queries.worksites());
  const [open, setOpen] = useState<Named | null>(null);
  const named = worksites.data?.worksites ?? [];
  return (
    <Page title="Settings">
      <Loaded answer={settings}>
        {(held) => (
          <div class="settings">
            <Notices settings={held} />
            <General settings={held} engines={engines} worksites={named} onOpen={setOpen} />
            {engines.data && (
              <Worksites
                settings={held}
                engines={engines.data}
                worksites={named}
                onOpen={setOpen}
              />
            )}
            <Look />
            <OnlyInTheFile settings={held} />
            {open && engines.data && (
              <WorksiteDialog
                worksite={open}
                settings={held}
                engines={engines.data}
                onClose={() => setOpen(null)}
              />
            )}
          </div>
        )}
      </Loaded>
    </Page>
  );
}

function General({
  settings,
  engines,
  worksites,
  onOpen,
}: {
  settings: SettingsResponse;
  engines: Answer<EnginesResponse>;
  worksites: Named[];
  onOpen: (worksite: Named) => void;
}) {
  const [draft, setDraft] = useState<Chosen | null>(null);
  const [numbers, setNumbers] = useState<Partial<Record<NumberName, string>>>({});
  const [version, setVersion] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const set = draft ?? settings;
  const touched = () => {
    setVersion((held) => held ?? settings.version);
    setSaved(false);
  };
  const reset = () => {
    setDraft(null);
    setNumbers({});
    setVersion(null);
  };
  const saving = useSending(async () => {
    const change: EditSettings = { version: version ?? settings.version };
    if (draft) Object.assign(change, { engines: draft.engines, models: draft.models });
    for (const { name } of NUMBERS) {
      const text = numbers[name];
      if (text !== undefined) change[name] = Number(text);
    }
    try {
      await saveSettings(change);
    } catch (error) {
      if (isLate(error)) reset();
      throw error;
    }
    reset();
    setSaved(true);
  });
  const locked = saving.sending || settings.problem !== null;
  const first = engines.data?.engines[0]?.name ?? "";
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        void saving.send();
      }}
    >
      <Loaded answer={engines}>
        {(known) =>
          AREAS.map((area) => {
            const weak = area.name === "checker" && weakCheck(set, null, first);
            const others = worksites.filter(({ key }) => isApart(settings, key, area, first));
            return (
              <fieldset key={area.name} class="settings-group area" disabled={locked}>
                <legend>{area.title}</legend>
                <p class="quiet">{area.lead}</p>
                <AreaFields
                  area={area}
                  set={set}
                  worksite={null}
                  engines={known}
                  onChange={(next) => {
                    touched();
                    setDraft(next);
                  }}
                />
                {weak && <p class="area-note">{weak}</p>}
                {others.length > 0 && (
                  <p>
                    Different in{" "}
                    {others.map((one, index) => (
                      <>
                        {index > 0 && ", "}
                        <button type="button" class="link" onClick={() => onOpen(one)}>
                          {one.label}
                        </button>
                      </>
                    ))}
                  </p>
                )}
              </fieldset>
            );
          })
        }
      </Loaded>
      <p class="quiet">
        A change counts the next time an agent starts or a check runs. An agent that has begun stays
        with its engine.
      </p>
      <EngineList engines={engines} />
      <fieldset class="settings-group area" disabled={locked}>
        <legend>Upkeep</legend>
        {NUMBERS.map(({ name, label, least, hint }) => (
          <Field key={name} label={label} hint={hint}>
            <input
              type="number"
              inputMode="numeric"
              required
              min={least}
              step={1}
              value={numbers[name] ?? settings[name]}
              onInput={(event) => {
                const { value } = event.currentTarget;
                touched();
                setNumbers((held) => ({ ...held, [name]: value }));
              }}
            />
          </Field>
        ))}
      </fieldset>
      <Failure message={saving.failure} />
      <div class="buttons settings-save">
        <button type="submit" class="button strong" disabled={locked || version === null}>
          Save
        </button>
        {saved && (
          <span class="quiet" role="status">
            Saved. It counts from now on.
          </span>
        )}
      </div>
    </form>
  );
}

function Worksites({
  settings,
  engines,
  worksites,
  onOpen,
}: {
  settings: SettingsResponse;
  engines: EnginesResponse;
  worksites: Named[];
  onOpen: (worksite: Named) => void;
}) {
  const first = engines.engines[0]?.name ?? "";
  return (
    <section class="settings-group" aria-labelledby="settings-worksites">
      <h2 id="settings-worksites">Worksites</h2>
      <p class="quiet">Each works as set above, but for what it has of its own.</p>
      {worksites.map((one) => {
        const apart = AREAS.filter((area) => isApart(settings, one.key, area, first));
        const { folder, only } = settings.copies[one.key] ?? { folder: null, only: null };
        const weak = apart.length > 0 && weakCheck(settings, one.key, first);
        return (
          <section key={one.key} class="settings-worksite" aria-label={one.label}>
            <h3>{one.label}</h3>
            <p class="quiet">{one.key}</p>
            {apart.length === 0 && !folder && !only && <p>The same as everywhere.</p>}
            <dl class="facts">
              {apart
                .flatMap((area) => ownInWords(settings, one.key, area, engines.engines))
                .map(({ name, own, usual }) => (
                  <div key={name}>
                    <dt>{name}</dt>
                    <dd>
                      {own} {usual && <span class="quiet">(everywhere else {usual})</span>}
                    </dd>
                  </div>
                ))}
              {folder && (
                <div>
                  <dt>Working copies in</dt>
                  <dd>
                    <code>{folder}</code>
                  </dd>
                </div>
              )}
              {only && (
                <div>
                  <dt>They have only</dt>
                  <dd>{["the worksite's own folder", ...only].join(", ")}</dd>
                </div>
              )}
            </dl>
            {weak && <p class="area-note">Checker: {weak}</p>}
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
        );
      })}
    </section>
  );
}

function WorksiteDialog({
  worksite: { key, label },
  settings: now,
  engines,
  onClose,
}: {
  worksite: Named;
  settings: SettingsResponse;
  engines: EnginesResponse;
  onClose: () => void;
}) {
  const [settings] = useState(now);
  const [set, setSet] = useState<Chosen>(settings);
  const first = engines.engines[0]?.name ?? "";
  const [open, setOpen] = useState(() =>
    AREAS.filter((area) => isApart(settings, key, area, first)).map(({ name }) => name),
  );
  const copies = settings.copies[key] ?? { folder: null, only: null };
  const [folder, setFolder] = useState(copies.folder ?? "");
  const [some, setSome] = useState(copies.only !== null);
  const [only, setOnly] = useState((copies.only ?? []).join("\n"));

  /** Gives up what the worksite has of its own in an area, on every engine. */
  const giveUp = (area: Area) => {
    const roles = [area, ...partsOf(set, key, area, first).parts].map(({ role }) => role);
    const cleared = Object.entries(set.worksite_models[key] ?? {}).map(([engine, models]) => [
      engine,
      { ...models, ...Object.fromEntries(roles.map((role) => [role, NOTHING[role]])) },
    ]);
    const own = { ...(set.worksite_engines[key] ?? NOBODY), [area.name]: null };
    setSet({
      ...set,
      worksite_engines: { ...set.worksite_engines, [key]: own },
      worksite_models: { ...set.worksite_models, [key]: Object.fromEntries(cleared) },
    });
    setOpen((held) => held.filter((name) => name !== area.name));
  };
  const lines = only
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);
  const weak = weakCheck(set, key, first);
  return (
    <FormDialog
      title={label}
      submit="Save"
      onClose={onClose}
      onSubmit={() =>
        saveSettings({
          version: settings.version,
          worksite_engines: set.worksite_engines,
          worksite_models: set.worksite_models,
          copies: {
            ...settings.copies,
            [key]: { folder: folder.trim() || null, only: some ? lines : null },
          },
        })
      }
    >
      {AREAS.map((area) => {
        const isOpen = open.includes(area.name);
        return (
          <section key={area.name} class="area" aria-label={area.title}>
            <h3>{area.title}</h3>
            {isOpen ? (
              <>
                <AreaFields
                  area={area}
                  set={set}
                  worksite={key}
                  engines={engines}
                  onChange={setSet}
                />
                <button type="button" class="link" onClick={() => giveUp(area)}>
                  Use the same as everywhere
                </button>
              </>
            ) : (
              <>
                <p>As everywhere: {areaInWords(set, null, area, engines.engines)}</p>
                <button
                  type="button"
                  class="button small"
                  aria-label={`Make ${area.title} different here`}
                  onClick={() => setOpen((held) => [...held, area.name])}
                >
                  Make it different here
                </button>
              </>
            )}
            {area.name === "checker" && weak && <p class="area-note">{weak}</p>}
          </section>
        );
      })}
      <Field
        label="Folder for working copies"
        hint="A full path on the machine that Hopper runs on. Empty keeps them with Hopper's own files."
      >
        <input value={folder} onInput={(event) => setFolder(event.currentTarget.value)} />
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
          <textarea rows={3} value={only} onInput={(event) => setOnly(event.currentTarget.value)} />
        </Field>
      )}
    </FormDialog>
  );
}
