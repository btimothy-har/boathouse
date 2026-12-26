import { Field } from "../ui/Dialog";
import type {
  EngineState,
  ModelChoice,
  ModelsChoice,
  OfferedModel,
  OpenSettings,
  WorksiteKey,
} from "../wire";

type Role = keyof ModelsChoice;
/** What the person changed and did not save yet, by the name of the engine. */
export type ModelsByEngine = Record<string, ModelsChoice>;

const ROLES: [Role, string][] = [
  ["foreman", "Foreman"],
  ["job_high", "Job high"],
  ["job_default", "Job default"],
  ["job_low", "Job low"],
  ["checker", "Checker"],
  ["summary", "Channel summary"],
  ["subagents", "Subagents"],
];
/** Whose model a role takes when it has none of its own, in this order. */
const BEHIND: Partial<Record<Role, Role[]>> = {
  job_high: ["job_default"],
  job_low: ["job_default"],
  summary: ["job_low", "job_default"],
};
const UNSET: ModelChoice = { model: null, effort: null };
const NOTHING: ModelsChoice = {
  foreman: UNSET,
  job_high: UNSET,
  job_default: UNSET,
  job_low: UNSET,
  checker: UNSET,
  summary: UNSET,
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
  /** What holds for a worksite that sets nothing itself. Only for a worksite. */
  everywhere?: ModelsChoice | undefined;
  onChange: (choice: ModelsChoice) => void;
}) {
  const { name, offers } = engine;
  const models = offers?.models ?? [];
  const mine = choice ?? NOTHING;
  const usual = everywhere ?? NOTHING;
  const change = (role: Role, field: keyof ModelChoice, text: string) =>
    onChange({ ...mine, [role]: { ...mine[role], [field]: text || null } });

  /** What a role gets while its own field is empty. The server looks in the same order. */
  const inherited = (role: Role, field: keyof ModelChoice) => {
    const behind = (BEHIND[role] ?? []).map((next) => mine[next][field] ?? usual[next][field]);
    return usual[role][field] ?? behind.find((set) => set !== null) ?? null;
  };
  const unset = (role: Role, field: keyof ModelChoice) => {
    const set = inherited(role, field);
    const word = models.find((one) => field === "model" && one.name === set)?.label ?? set;
    return word ? `Not set: ${word}` : "Not set";
  };
  /** The words that the role's model takes, or all of them when nobody can say which model it is. */
  const effortsOf = (role: Role) => {
    const model = mine[role].model ?? inherited(role, "model");
    return models.find((one) => one.name === model)?.efforts ?? offers?.efforts ?? [];
  };
  const takes = (role: Role, field: keyof ModelChoice) => {
    if (role !== "subagents" || !offers) return true;
    return field === "model" ? offers.subagent_model : offers.subagent_effort;
  };
  const refused = (["model", "effort"] as const).filter((field) => !takes("subagents", field));

  return (
    <>
      <p class="quiet">Where nothing is set, {name} uses what it is set to on the machine.</p>
      {offers?.models_problem && <p class="failure">{offers.models_problem}</p>}
      {ROLES.map(([role, label]) => {
        const { model, effort } = mine[role];
        const efforts = effortsOf(role);
        return (
          <div key={role} class="field-pair">
            {takes(role, "model") && (
              <Field label={`${label} model`}>
                <select
                  value={model ?? ""}
                  onChange={(event) => change(role, "model", event.currentTarget.value)}
                >
                  <option value="">{unset(role, "model")}</option>
                  {model && !models.some(({ name }) => name === model) && (
                    <option value={model}>{model} (not in the list)</option>
                  )}
                  <ModelOptions models={models} />
                </select>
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
                      {offers ? `${effort} (not for this model)` : effort}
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

/** The models under who provides them, in the order of the engine. */
export function ModelOptions({ models }: { models: OfferedModel[] }) {
  const groups = new Map<string | null, OfferedModel[]>();
  for (const one of models) groups.set(one.group, [...(groups.get(one.group) ?? []), one]);
  return (
    <>
      {[...groups].map(([group, all]) => {
        const options = all.map(({ name, label }) => (
          <option key={name} value={name}>
            {label}
          </option>
        ));
        return group ? (
          <optgroup key={group} label={group}>
            {options}
          </optgroup>
        ) : (
          options
        );
      })}
    </>
  );
}

/** What is set for one worksite alone, in words. */
export function worksiteModels(settings: OpenSettings, worksite: WorksiteKey): [string, string][] {
  return Object.entries(settings.worksite_models[worksite] ?? {}).flatMap(([engine, choice]) =>
    ROLES.flatMap(([role, label]): [string, string][] => {
      const { model, effort } = choice[role];
      const words = [model, effort && `effort ${effort}`].filter(Boolean).join(", ");
      return words ? [[`${label} on ${engine}`, words]] : [];
    }),
  );
}
