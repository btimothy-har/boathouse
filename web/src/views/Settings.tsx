import { useEffect, useState } from "preact/hooks";
import { type Answer, isLate, queries, saveSettings, useQuery } from "../data";
import { Failure, Field, useSending } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import { Page } from "../ui/Shell";
import type { EditSettings, EngineChoice, EnginesResponse, SettingsResponse } from "../wire";
import { EngineField, EngineList, ROLES } from "./Engines";
import { Look } from "./Look";
import { ModelFields, type ModelsByEngine } from "./Models";
import { WorksiteSettings } from "./WorksiteSettings";

type NumberName = "check_minutes" | "leftover_days" | "backups" | "log_days";

const NUMBERS: { name: NumberName; label: string; least: number; hint: string }[] = [
  {
    name: "check_minutes",
    label: "Minutes a check may take",
    least: 1,
    hint: "A check of a Blueprint's step that takes longer is given up, and the blueprint waits for an answer.",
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
            <WorksiteSettings settings={held} engines={engines.data} />
            <Look />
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
      await saveSettings(change);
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
