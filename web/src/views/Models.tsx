import { Field } from "../ui/Dialog";
import type { EngineState, ModelChoice, ModelsChoice, OpenSettings, PlaceKey } from "../wire";

type Role = keyof ModelsChoice;
/** What the person changed and did not save yet, by the name of the engine. */
export type ModelsByEngine = Record<string, ModelsChoice>;

const ROLES: [Role, string][] = [
  ["foreman", "Foreman"],
  ["job_high", "Job high"],
  ["job_default", "Job default"],
  ["job_low", "Job low"],
  ["checker", "Checker"],
  ["subagents", "Subagents"],
];
const UNSET: ModelChoice = { model: null, effort: null };
const NOTHING: ModelsChoice = {
  foreman: UNSET,
  job_high: UNSET,
  job_default: UNSET,
  job_low: UNSET,
  checker: UNSET,
  subagents: UNSET,
};

/** A model and an effort for each role, for one engine. */
export function ModelFields({
  engine,
  choice,
  everywhere,
  onChange,
}: {
  engine: EngineState;
  choice: ModelsChoice | undefined;
  /** What holds for a place that sets nothing itself. Only for a place. */
  everywhere?: ModelsChoice | undefined;
  onChange: (choice: ModelsChoice) => void;
}) {
  const { name, offers } = engine;
  const mine = choice ?? NOTHING;
  const usual = everywhere ?? NOTHING;
  const change = (role: Role, field: keyof ModelChoice, text: string) =>
    onChange({ ...mine, [role]: { ...mine[role], [field]: text.trim() || null } });

  /** What a role gets while its own field is empty. The server looks in the same order. */
  const unset = (role: Role, field: keyof ModelChoice) => {
    const isLevel = role === "job_high" || role === "job_low";
    const word =
      usual[role][field] ??
      (isLevel ? (mine.job_default[field] ?? usual.job_default[field]) : null);
    return word ? `Not set: ${word}` : "Not set";
  };
  const takes = (role: Role, field: keyof ModelChoice) => {
    if (role !== "subagents" || !offers) return true;
    return field === "model" ? offers.subagent_model : offers.subagent_effort;
  };
  const refused = (["model", "effort"] as const).filter((field) => !takes("subagents", field));

  return (
    <>
      <p class="quiet">
        In {name}'s own words. Where nothing is set, {name} uses what it is set to on the machine.
      </p>
      {ROLES.map(([role, label]) => {
        const { model, effort } = mine[role];
        const efforts = offers?.efforts ?? [];
        return (
          <div key={role} class="field-pair">
            {takes(role, "model") && (
              <Field label={`${label} model`}>
                <input
                  value={model ?? ""}
                  placeholder={unset(role, "model")}
                  autocomplete="off"
                  autocapitalize="off"
                  spellcheck={false}
                  onInput={(event) => change(role, "model", event.currentTarget.value)}
                />
              </Field>
            )}
            {takes(role, "effort") && (
              <Field label={`${label} effort`}>
                <select
                  value={effort ?? ""}
                  onChange={(event) => change(role, "effort", event.currentTarget.value)}
                >
                  <option value="">{unset(role, "effort")}</option>
                  {effort && !efforts.includes(effort) && (
                    <option value={effort}>
                      {offers ? `${effort} (not known to ${name})` : effort}
                    </option>
                  )}
                  {efforts.map((word) => (
                    <option key={word} value={word}>
                      {word}
                    </option>
                  ))}
                </select>
              </Field>
            )}
          </div>
        );
      })}
      {refused.length > 0 && (
        <p class="quiet">
          {name} cannot give subagents {refused.map((word) => `their own ${word}`).join(" or ")}.
        </p>
      )}
    </>
  );
}

/** What is set for one place alone, in words. */
export function placeModels(settings: OpenSettings, place: PlaceKey): [string, string][] {
  return Object.entries(settings.place_models[place] ?? {}).flatMap(([engine, choice]) =>
    ROLES.flatMap(([role, label]): [string, string][] => {
      const { model, effort } = choice[role];
      const words = [model, effort && `effort ${effort}`].filter(Boolean).join(", ");
      return words ? [[`${label} on ${engine}`, words]] : [];
    }),
  );
}
