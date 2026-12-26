import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import { queries, saveSettings, useQuery } from "../data";
import { Field, FormDialog } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import type {
  EngineChoice,
  EnginesResponse,
  OpenSettings,
  SettingsResponse,
  WorksiteKey,
} from "../wire";
import { EngineField, ROLES } from "./Engines";
import { ModelFields, worksiteModels } from "./Models";

const NOBODY: EngineChoice = { foreman: null, operator: null, checker: null };
const NO_COPIES = { folder: null, only: null };

/** What is set for each worksite alone. */
export function WorksiteSettings({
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
      onSubmit={() => saveSettings({ version: settings.version, ...change() })}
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
