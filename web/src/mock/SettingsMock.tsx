import { useState } from "preact/hooks";
import { isLate, queries, saveSettings, useQuery } from "../data";
import { go, hrefTo, type SettingsTab } from "../route";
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
  type AreaName,
  areaInWords,
  type Chosen,
  isApart,
  NOBODY,
  NOTHING,
  ownInWords,
  partsOf,
} from "./choices";
import { Look } from "./Look";
import "./mock.css";
import { STATES } from "./states";

type Named = { key: WorksiteKey; label: string };

/** The two ways to split the page that the mock shows. */
type Split = "subject" | "role";
interface Tab {
  id: SettingsTab;
  name: string;
  areas: AreaName[];
}
const REST: Tab[] = [
  { id: "worksites", name: "Worksites", areas: [] },
  { id: "look", name: "Look", areas: [] },
  { id: "upkeep", name: "Upkeep", areas: [] },
];
const SPLITS: Record<Split, Tab[]> = {
  subject: [{ id: "agents", name: "Agents", areas: ["foreman", "operator", "checker"] }, ...REST],
  role: [
    { id: "foreman", name: "Foreman", areas: ["foreman"] },
    { id: "jobs", name: "Jobs", areas: ["operator"] },
    { id: "checker", name: "Checker", areas: ["checker"] },
    ...REST,
  ],
};
const SPLIT = "hopper:mock-split";

/** The settings in tabs. A bar above them changes the made-up settings and the split, and shows today's page. */
export function SettingsMock({ tab }: { tab?: SettingsTab | undefined }) {
  const [today, setToday] = useState(false);
  const [round, setRound] = useState(0);
  const [split, setSplit] = useState<Split>(() =>
    localStorage.getItem(SPLIT) === "role" ? "role" : "subject",
  );
  const settings = useQuery(queries.settings());
  const put = async (state: (typeof STATES)[number][1]) => {
    if (!settings.data) return;
    await saveSettings({ version: settings.data.version, ...state });
    setRound((held) => held + 1);
  };
  const cut = (name: Split, words: string) => (
    <button
      type="button"
      class="button small"
      aria-pressed={!today && split === name}
      onClick={() => {
        localStorage.setItem(SPLIT, name);
        setSplit(name);
        setToday(false);
        go({ view: "settings" });
      }}
    >
      {words}
    </button>
  );
  return (
    <div class="mock">
      <div class="mock-bar">
        <strong>Mock</strong>
        {cut("subject", "4 tabs")}
        {cut("role", "6 tabs")}
        <button
          type="button"
          class="button small"
          aria-pressed={today}
          onClick={() => setToday(true)}
        >
          Today's page
        </button>
        <span class="mock-gap" />
        {STATES.map(([name, state]) => (
          <ActionButton key={name} name={name} look="button small" action={() => put(state)} />
        ))}
      </div>
      <div class="mock-page" key={round}>
        {today ? <SettingsView /> : <NewSettings tabs={SPLITS[split]} open={tab} />}
      </div>
    </div>
  );
}

function NewSettings({ tabs, open }: { tabs: Tab[]; open: SettingsTab | undefined }) {
  const settings = useQuery(queries.settings());
  const engines = useQuery(queries.engines());
  const named = useQuery(queries.worksites()).data?.worksites ?? [];
  const [worksite, setWorksite] = useState<Named | null>(null);
  // One draft and one Save for all tabs, so that nothing is lost on the way from one to another.
  const [draft, setDraft] = useState<Chosen | null>(null);
  const [numbers, setNumbers] = useState<Partial<Record<NumberName, string>>>({});
  const [version, setVersion] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  /** Whether something changed since the last Save, so that what went wrong there is no longer true. */
  const [since, setSince] = useState(false);
  const tab = tabs.find(({ id }) => id === open) ?? tabs[0];

  const reset = () => {
    setDraft(null);
    setNumbers({});
    setVersion(null);
  };
  const touched = (now: SettingsResponse) => {
    setVersion((held) => held ?? now.version);
    setSaved(false);
    setSince(true);
  };
  const saving = useSending(async () => {
    setSince(false);
    const now = settings.data;
    if (!now) return;
    const change: EditSettings = { version: version ?? now.version };
    if (draft) Object.assign(change, { engines: draft.engines, models: draft.models });
    for (const { name, label, least } of NUMBERS) {
      const text = numbers[name];
      if (text === undefined) continue;
      const number = Number(text);
      if (text.trim() === "" || !Number.isInteger(number) || number < least) {
        go({ view: "settings", tab: "upkeep" });
        throw new Error(`"${label}" has to be a whole number, ${least} or more.`);
      }
      change[name] = number;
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

  const inUpkeep = Object.keys(numbers).length > 0;
  /** Whether a tab has something that is not saved yet. */
  const waits = ({ id, areas }: Tab) => {
    if (id === "upkeep") return inUpkeep;
    const held = settings.data;
    if (!draft || !held) return false;
    return AREAS.filter(({ name }) => areas.includes(name)).some(
      (area) =>
        draft.engines[area.name] !== held.engines[area.name] ||
        Object.entries(draft.models).some(([engine, models]) =>
          [...area.rows, ...area.parts].some(({ role }) => {
            const was = (held.models[engine] ?? NOTHING)[role];
            return models[role].model !== was.model || models[role].effort !== was.effort;
          }),
        ),
    );
  };
  const changed = draft !== null || inUpkeep;
  const locked = saving.sending || !!settings.data?.problem;
  const first = engines.data?.engines[0]?.name ?? "";
  if (!tab) return null;

  return (
    <Page
      title="Settings"
      foot={
        (changed || saved || (saving.failure && !since)) && (
          <div class="settings-foot">
            <Failure message={since ? null : saving.failure} />
            {changed && (
              <div class="buttons">
                <button
                  type="button"
                  class="button strong"
                  disabled={locked}
                  onClick={() => void saving.send()}
                >
                  Save
                </button>
                <button type="button" class="button" disabled={locked} onClick={reset}>
                  Discard
                </button>
                <span class="quiet">
                  Not saved yet:{" "}
                  {tabs
                    .filter(waits)
                    .map(({ name }) => name)
                    .join(", ")}
                </span>
              </div>
            )}
            {saved && !changed && (
              <p class="quiet" role="status">
                Saved. It counts from now on.
              </p>
            )}
          </div>
        )
      }
    >
      <nav class="settings-tabs" aria-label="Settings">
        {tabs.map((one) => (
          <a
            key={one.id}
            href={hrefTo({ view: "settings", tab: one.id })}
            aria-current={one === tab ? "page" : undefined}
          >
            {one.name}
            {waits(one) && <span class="settings-dot" role="img" aria-label="not saved yet" />}
          </a>
        ))}
      </nav>
      <Loaded answer={settings}>
        {(held) => (
          <div class="settings">
            <Notices settings={held} />
            {tab.areas.length > 0 && (
              <Loaded answer={engines}>
                {(known) => (
                  <>
                    {AREAS.filter(({ name }) => tab.areas.includes(name)).map((area) => (
                      <AreaForm
                        key={area.name}
                        area={area}
                        set={draft ?? held}
                        locked={locked}
                        engines={known}
                        others={named.filter(({ key }) => isApart(held, key, area, first))}
                        onOpen={setWorksite}
                        onChange={(next) => {
                          touched(held);
                          setDraft(next);
                        }}
                      />
                    ))}
                    <p class="quiet">
                      A change counts the next time an agent starts or a check runs. An agent that
                      has begun stays with its engine.
                    </p>
                  </>
                )}
              </Loaded>
            )}
            {tab.id === "agents" && <EngineList engines={engines} />}
            {tab.id === "worksites" && engines.data && (
              <Worksites
                settings={held}
                engines={engines.data}
                worksites={named}
                onOpen={setWorksite}
              />
            )}
            {tab.id === "look" && <Look />}
            {tab.id === "upkeep" && (
              <>
                <Upkeep
                  settings={held}
                  numbers={numbers}
                  locked={locked}
                  onChange={(name, value) => {
                    touched(held);
                    setNumbers((all) => ({ ...all, [name]: value }));
                  }}
                />
                {!tabs.some(({ id }) => id === "agents") && <EngineList engines={engines} />}
                <OnlyInTheFile settings={held} />
              </>
            )}
            {worksite && engines.data && (
              <WorksiteDialog
                worksite={worksite}
                settings={held}
                engines={engines.data}
                onClose={() => setWorksite(null)}
                // What waits in the tabs was made from the file before, which this has just changed.
                onSaved={() => setVersion(null)}
              />
            )}
          </div>
        )}
      </Loaded>
    </Page>
  );
}

function AreaForm({
  area,
  set,
  locked,
  engines,
  others,
  onOpen,
  onChange,
}: {
  area: Area;
  set: Chosen;
  locked: boolean;
  engines: EnginesResponse;
  /** The worksites that have something of their own here. */
  others: Named[];
  onOpen: (worksite: Named) => void;
  onChange: (set: Chosen) => void;
}) {
  return (
    <fieldset class="settings-group area" disabled={locked}>
      <legend>{area.title}</legend>
      <p class="quiet">{area.lead}</p>
      <AreaFields area={area} set={set} worksite={null} engines={engines} onChange={onChange} />
      {others.length > 0 && (
        <p>
          Different in{" "}
          {others.map((one, index) => (
            <span key={one.key}>
              {index > 0 && ", "}
              <button type="button" class="link" onClick={() => onOpen(one)}>
                {one.label}
              </button>
            </span>
          ))}
        </p>
      )}
    </fieldset>
  );
}

function Upkeep({
  settings,
  numbers,
  locked,
  onChange,
}: {
  settings: SettingsResponse;
  numbers: Partial<Record<NumberName, string>>;
  locked: boolean;
  onChange: (name: NumberName, value: string) => void;
}) {
  return (
    <fieldset class="settings-group area" disabled={locked}>
      <legend>Upkeep</legend>
      {NUMBERS.map(({ name, label, least, hint }) => (
        <Field key={name} label={label} hint={hint}>
          <input
            type="number"
            inputMode="numeric"
            min={least}
            step={1}
            value={numbers[name] ?? settings[name]}
            onInput={(event) => onChange(name, event.currentTarget.value)}
          />
        </Field>
      ))}
    </fieldset>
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
      <p class="quiet">Each works as set for all, but for what it has of its own.</p>
      {worksites.map((one) => {
        const apart = AREAS.filter((area) => isApart(settings, one.key, area, first));
        const { folder, only } = settings.copies[one.key] ?? { folder: null, only: null };
        return (
          <section key={one.key} class="settings-worksite" aria-label={one.label}>
            <h3>{one.label}</h3>
            <p class="quiet">{one.key}</p>
            {apart.length === 0 && !folder && !only && <p>The same as everywhere.</p>}
            <dl class="facts">
              {apart
                .flatMap((area) => ownInWords(settings, one.key, area, engines.engines))
                .map(({ name, own }) => (
                  <div key={name}>
                    <dt>{name}</dt>
                    <dd>{own}</dd>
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
  onSaved,
}: {
  worksite: Named;
  settings: SettingsResponse;
  engines: EnginesResponse;
  onClose: () => void;
  onSaved: () => void;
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
    const roles = [...area.rows, ...partsOf(set, key, area, first).parts].map(({ role }) => role);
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
  return (
    <FormDialog
      title={label}
      submit="Save"
      onClose={onClose}
      onSubmit={async () => {
        await saveSettings({
          version: settings.version,
          worksite_engines: set.worksite_engines,
          worksite_models: set.worksite_models,
          copies: {
            ...settings.copies,
            [key]: { folder: folder.trim() || null, only: some ? lines : null },
          },
        });
        onSaved();
      }}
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
