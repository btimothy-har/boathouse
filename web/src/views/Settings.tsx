import type { ComponentChildren } from "preact";
import { useEffect, useState } from "preact/hooks";
import { type Answer, ApiError, api, cache, queries, useQuery } from "../data";
import { Failure, Field, FormDialog, useSending } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import { Page } from "../ui/Shell";
import type {
  EditSettings,
  EngineChoice,
  EnginesResponse,
  OpenSettings,
  SettingsResponse,
  WorksiteKey,
} from "../wire";
import { ModelFields, type ModelsByEngine, worksiteModels } from "./Models";

const ROLES: [keyof EngineChoice, string][] = [
  ["foreman", "Foreman"],
  ["operator", "Operator"],
  ["checker", "Checker"],
];
const NOBODY: EngineChoice = { foreman: null, operator: null, checker: null };
const NO_COPIES = { folder: null, only: null };

type NumberName = "check_minutes" | "leftover_days" | "backups" | "log_days";

const NUMBERS: { name: NumberName; label: string; least: number; hint: string }[] = [
  {
    name: "check_minutes",
    label: "Minutes a check may take",
    least: 1,
    hint: "A check of a Plan's step that takes longer is given up, and the plan waits for an answer.",
  },
  {
    name: "leftover_days",
    label: "Days a leftover branch or worktree stays",
    least: 0,
    hint: "Counted from when an agent's branch or worktree was last used. 0 keeps them all.",
  },
  {
    name: "backups",
    label: "Daily backups to keep",
    least: 0,
    hint: "A lower number removes the oldest ones. 0 makes no new ones and leaves those there are.",
  },
  {
    name: "log_days",
    label: "Days of the request log to keep",
    least: 1,
    hint: "A lower number removes the oldest days.",
  },
];

/** Saves, and shows what the server then has. When somebody else was faster, it reads what they left. */
async function save(change: EditSettings): Promise<void> {
  try {
    cache.put(queries.settings(), await api.editSettings(change));
  } catch (error) {
    if (isLate(error)) cache.again(queries.settings().path);
    throw error;
  }
}

const isLate = (error: unknown) => error instanceof ApiError && error.kind === "conflict";

export function SettingsView() {
  const settings = useQuery(queries.settings());
  const engines = useQuery(queries.engines());
  // The feed does not tell of a change in the file, so what is still held from an earlier visit may be old.
  // biome-ignore lint/correctness/useExhaustiveDependencies: only when the page opens
  useEffect(() => {
    if (settings.data) settings.retry();
    if (engines.data) engines.retry();
  }, []);

  return (
    <Page title="Settings">
      <Loaded answer={settings}>
        {(held) => (
          <div class="settings">
            <Notices settings={held} />
            <General settings={held} engines={engines} />
            <Worksites settings={held} engines={engines.data} />
            <OnlyInTheFile settings={held} />
          </div>
        )}
      </Loaded>
    </Page>
  );
}

function Notices({ settings }: { settings: SettingsResponse }) {
  const waits = settings.waits_for_restart;
  return (
    <>
      {settings.problem && (
        <div class="failure" role="alert">
          <p>
            The file with the settings cannot be used, so what it said before still holds. Put it
            right on the machine, and then you can change settings here again.
          </p>
          <p>{settings.problem}</p>
        </div>
      )}
      {waits.length > 0 && (
        <p class="settings-note" role="status">
          Restart Hopper for the new <code>{waits.join(" and ")}</code> to count.
        </p>
      )}
    </>
  );
}

function General({
  settings,
  engines,
}: {
  settings: SettingsResponse;
  engines: Answer<EnginesResponse>;
}) {
  const [choice, setChoice] = useState<Partial<EngineChoice>>({});
  const [models, setModels] = useState<ModelsByEngine>({});
  const [numbers, setNumbers] = useState<Partial<Record<NumberName, string>>>({});
  // The file that the first change was made from. What is saved must not hide a newer one.
  const [version, setVersion] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);

  const reset = () => {
    setChoice({});
    setModels({});
    setNumbers({});
    setVersion(null);
  };
  const touched = () => {
    setVersion((held) => held ?? settings.version);
    setSaved(false);
  };

  const saving = useSending(async () => {
    const change: EditSettings = { version: version ?? settings.version };
    if (Object.keys(choice).length > 0) change.engines = { ...settings.engines, ...choice };
    if (Object.keys(models).length > 0) change.models = { ...settings.models, ...models };
    for (const { name } of NUMBERS) {
      const text = numbers[name];
      if (text !== undefined) change[name] = Number(text);
    }
    try {
      await save(change);
    } catch (error) {
      if (isLate(error)) reset();
      throw error;
    }
    reset();
    setSaved(true);
  });

  const first = engines.data?.engines[0]?.name;
  const locked = saving.sending || settings.problem !== null;
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        void saving.send();
      }}
    >
      <fieldset class="settings-group" disabled={locked}>
        <legend>Engines</legend>
        <p class="quiet">
          Which engine works in each role. A change counts for new agents and the next check. An
          agent that has begun stays with its engine.
        </p>
        {ROLES.map(([role, name]) => (
          <EngineField
            key={role}
            label={name}
            unset={first ? `Not set: ${first}` : "Not set"}
            value={{ ...settings.engines, ...choice }[role]}
            engines={engines.data}
            onChange={(engine) => {
              touched();
              setChoice((held) => ({ ...held, [role]: engine }));
            }}
          />
        ))}
      </fieldset>
      <EngineList engines={engines} />
      {engines.data?.engines.map((engine) => (
        <fieldset key={engine.name} class="settings-group" disabled={locked}>
          <legend>Models for {engine.name}</legend>
          <p class="quiet">
            The Foreman picks the level of a job. A change counts the next time an agent starts or a
            check runs.
          </p>
          <ModelFields
            engine={engine}
            choice={models[engine.name] ?? settings.models[engine.name]}
            onChange={(choice) => {
              touched();
              setModels((held) => ({ ...held, [engine.name]: choice }));
            }}
          />
        </fieldset>
      ))}

      <fieldset class="settings-group" disabled={locked}>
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

function EngineField({
  label,
  unset,
  value,
  engines,
  onChange,
}: {
  label: string;
  /** What it means to choose none. */
  unset: string;
  value: string | null;
  engines: EnginesResponse | undefined;
  onChange: (engine: string | null) => void;
}) {
  const known = engines?.engines ?? [];
  const isKnown = known.some(({ name }) => name === value);
  return (
    <Field label={label}>
      <select value={value ?? ""} onChange={(event) => onChange(event.currentTarget.value || null)}>
        <option value="">{unset}</option>
        {value && !isKnown && (
          <option value={value}>{engines ? `${value} (not in this Hopper)` : value}</option>
        )}
        {known.map(({ name, problem }) => (
          <option key={name} value={name}>
            {problem ? `${name} (not ready)` : name}
          </option>
        ))}
      </select>
    </Field>
  );
}

/** What this Hopper can work with. Asking the engines takes a moment, so the rest of the page does not wait. */
function EngineList({ engines }: { engines: Answer<EnginesResponse> }) {
  return (
    <section class="settings-group" aria-label="Engines here">
      <Loaded answer={engines}>
        {(held) => (
          <ul class="engines">
            {held.engines.map(({ name, version, problem }) => (
              <li key={name}>
                <strong>{name}</strong>{" "}
                {problem ? <span class="failure">Not ready: {problem}</span> : `Ready, ${version}`}
              </li>
            ))}
          </ul>
        )}
      </Loaded>
      {engines.data && (
        <button type="button" class="button small" onClick={engines.retry}>
          Look again
        </button>
      )}
    </section>
  );
}

function Worksites({
  settings,
  engines,
}: {
  settings: SettingsResponse;
  engines: EnginesResponse | undefined;
}) {
  const worksites = useQuery(queries.worksites());
  const [open, setOpen] = useState<{ key: WorksiteKey; label: string } | null>(null);
  return (
    <section class="settings-group" aria-labelledby="settings-worksites">
      <h2 id="settings-worksites">Worksites</h2>
      <p class="quiet">What is set for one worksite goes before what is set for all.</p>
      <Loaded answer={worksites}>
        {({ worksites }) => {
          const named = new Map(worksites.map(({ key, label }) => [key, label]));
          // The file may name a worksite that Hopper does not have, or not yet.
          const { worksite_engines, worksite_models, copies, setup } = settings;
          for (const map of [worksite_engines, worksite_models, copies, setup]) {
            for (const key of Object.keys(map)) if (!named.has(key)) named.set(key, key);
          }
          if (named.size === 0) return <p class="quiet">There is no worksite yet.</p>;
          return [...named].map(([key, label]) => (
            <section key={key} class="settings-worksite" aria-label={label}>
              <h3>{label}</h3>
              {label !== key && <p class="quiet">{key}</p>}
              <WorksiteFacts settings={settings} worksite={key} />
              <button
                type="button"
                class="button small"
                aria-label={`Change ${label}`}
                disabled={settings.problem !== null}
                onClick={() => setOpen({ key, label })}
              >
                Change
              </button>
            </section>
          ));
        }}
      </Loaded>
      {open && (
        <WorksiteDialog
          worksite={open.key}
          label={open.label}
          settings={settings}
          engines={engines}
          onClose={() => setOpen(null)}
        />
      )}
    </section>
  );
}

function WorksiteFacts({
  settings,
  worksite,
}: {
  settings: SettingsResponse;
  worksite: WorksiteKey;
}) {
  const engines = settings.worksite_engines[worksite] ?? NOBODY;
  const { folder, only } = settings.copies[worksite] ?? NO_COPIES;
  const setup = settings.setup[worksite];
  const facts: [string, ComponentChildren][] = [];
  for (const [role, name] of ROLES) if (engines[role]) facts.push([name, engines[role]]);
  facts.push(...worksiteModels(settings, worksite));
  if (folder) facts.push(["Working copies in", <code>{folder}</code>]);
  if (only) {
    const folders = only.length > 0 ? `the worksite's own folder, ${only.join(", ")}` : "";
    facts.push(["They have only", folders || "the worksite's own folder"]);
  }
  if (setup) facts.push(["Set up with", <code>{setup}</code>]);
  if (facts.length === 0) return <p>Nothing is set for it alone.</p>;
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

function WorksiteDialog({
  worksite,
  label,
  settings: now,
  engines,
  onClose,
}: {
  worksite: WorksiteKey;
  label: string;
  settings: SettingsResponse;
  engines: EnginesResponse | undefined;
  onClose: () => void;
}) {
  // What the person looks at while they choose. A newer file is seen by opening this again.
  const [settings] = useState(now);
  const copies = settings.copies[worksite] ?? NO_COPIES;
  const [choice, setChoice] = useState(settings.worksite_engines[worksite] ?? NOBODY);
  const [models, setModels] = useState(settings.worksite_models[worksite] ?? {});
  const [folder, setFolder] = useState(copies.folder ?? "");
  const [some, setSome] = useState(copies.only !== null);
  const [only, setOnly] = useState((copies.only ?? []).join("\n"));

  const change = (): Pick<OpenSettings, "worksite_engines" | "worksite_models" | "copies"> => ({
    worksite_engines: { ...settings.worksite_engines, [worksite]: choice },
    worksite_models: { ...settings.worksite_models, [worksite]: models },
    copies: {
      ...settings.copies,
      [worksite]: { folder: folder.trim() || null, only: some ? readLines(only) : null },
    },
  });
  const usual = (role: keyof EngineChoice) => settings.engines[role] ?? engines?.engines[0]?.name;

  return (
    <FormDialog
      title={label}
      submit="Save"
      onClose={onClose}
      onSubmit={() => save({ version: settings.version, ...change() })}
    >
      {ROLES.map(([role, name]) => (
        <EngineField
          key={role}
          label={name}
          unset={usual(role) ? `As everywhere: ${usual(role)}` : "As everywhere"}
          value={choice[role]}
          engines={engines}
          onChange={(engine) => setChoice({ ...choice, [role]: engine })}
        />
      ))}
      {engines?.engines.map((engine) => (
        <details key={engine.name} class="models">
          <summary>Models for {engine.name}</summary>
          <ModelFields
            engine={engine}
            choice={models[engine.name]}
            everywhere={settings.models[engine.name]}
            onChange={(choice) => setModels((held) => ({ ...held, [engine.name]: choice }))}
          />
        </details>
      ))}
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

function OnlyInTheFile({ settings }: { settings: SettingsResponse }) {
  return (
    <section class="settings-group" aria-labelledby="settings-file">
      <h2 id="settings-file">Only in the file</h2>
      <p>
        These are changed in <code>{settings.file}</code> on the machine that Hopper runs on. A
        wrong port or name would lock you out of this page, and a set-up command runs on that
        machine.
      </p>
      <dl class="facts">
        <div>
          <dt>
            Port (<code>port</code>)
          </dt>
          <dd>{settings.port}. A change needs a restart</dd>
        </div>
        <div>
          <dt>
            Other names it is reached under (<code>hosts</code>)
          </dt>
          <dd>{settings.hosts.join(", ") || "None"}. A change needs a restart</dd>
        </div>
        <div>
          <dt>
            Set-up commands (<code>setup</code>)
          </dt>
          <dd>
            {Object.keys(settings.setup).length > 0
              ? "Shown with their worksites. A change counts for the next working copy"
              : "None"}
          </dd>
        </div>
      </dl>
    </section>
  );
}
