import { Fragment } from "preact";
import { useState } from "preact/hooks";
import { Field } from "../ui/Dialog";
import { EngineField } from "../views/Engines";
import { ModelOptions } from "../views/Models";
import type { EnginesResponse, ModelChoice, ModelsChoice, WorksiteKey } from "../wire";
import {
  type Area,
  behind,
  type Chosen,
  engineOf,
  inWords,
  isSet,
  lookUp,
  NOBODY,
  NOTHING,
  type Part,
  partsOf,
  type Role,
} from "./choices";

/** The engine of one area, with the models of that engine beside it. */
export function AreaFields({
  area,
  set,
  worksite,
  engines,
  onChange,
}: {
  area: Area;
  set: Chosen;
  /** The worksite that this is for alone, or null for all of them. */
  worksite: WorksiteKey | null;
  engines: EnginesResponse;
  onChange: (set: Chosen) => void;
}) {
  const [opened, setOpened] = useState<Role[]>([]);
  const first = engines.engines[0]?.name ?? "";
  const name = engineOf(set, worksite, area.name, first);
  const engine = engines.engines.find((one) => one.name === name);
  const offers = engine?.offers;
  const everywhere = engineOf(set, null, area.name, first);
  const all = set.models[name] ?? NOTHING;
  const mine = (worksite ? set.worksite_models[worksite]?.[name] : all) ?? NOTHING;
  const { shared, parts } = partsOf(set, worksite, area, first);

  const setEngine = (choice: string | null) => {
    if (!worksite) return onChange({ ...set, engines: { ...set.engines, [area.name]: choice } });
    const here = { ...(set.worksite_engines[worksite] ?? NOBODY), [area.name]: choice };
    onChange({ ...set, worksite_engines: { ...set.worksite_engines, [worksite]: here } });
  };
  const setModel = (role: Role, choice: ModelChoice) => {
    const models: ModelsChoice = { ...mine, [role]: choice };
    if (!worksite) return onChange({ ...set, models: { ...set.models, [name]: models } });
    const here = { ...set.worksite_models[worksite], [name]: models };
    onChange({ ...set, worksite_models: { ...set.worksite_models, [worksite]: here } });
  };

  /** What an empty picker says: what happens then, and which model or effort that is. */
  const blank = (role: Role, field: keyof ModelChoice, part?: Part) => {
    const usual = worksite ? all[role][field] : null;
    const next = behind(role);
    const value = usual ?? (next && lookUp(set, worksite, name, next)[field]);
    const word = field === "model" ? inWords(engine, { model: value, effort: null }) : value;
    let why = part?.same ?? `As set in ${name}`;
    if (usual) why = name === everywhere ? "As everywhere" : `Last chosen for ${name}`;
    // The value first: where the picker is narrow, the rest is cut.
    return word ? `${word} (${why.charAt(0).toLowerCase()}${why.slice(1)})` : why;
  };

  const modelOf = (role: Role, label?: string, part?: Part) => {
    const { model, effort } = mine[role];
    const models = offers?.models ?? [];
    return (
      <select
        aria-label={label}
        value={model ?? ""}
        onChange={(event) => setModel(role, { model: event.currentTarget.value || null, effort })}
      >
        <option value="">{blank(role, "model", part)}</option>
        {model && !models.some((one) => one.name === model) && (
          <option value={model}>{model} (not in the list)</option>
        )}
        <ModelOptions models={models} />
      </select>
    );
  };
  /** Nothing when the model cannot be told how hard to think. */
  const effortOf = (role: Role, label?: string, part?: Part) => {
    const { model, effort } = mine[role];
    const works = lookUp(set, worksite, name, role).model;
    const efforts =
      offers?.models.find((one) => one.name === works)?.efforts ?? offers?.efforts ?? [];
    if (efforts.length === 0 && !effort) return null;
    return (
      <select
        aria-label={label}
        value={effort ?? ""}
        onChange={(event) => setModel(role, { model, effort: event.currentTarget.value || null })}
      >
        <option value="">{blank(role, "effort", part)}</option>
        {effort && !efforts.includes(effort) && (
          <option value={effort}>{effort} (not for this model)</option>
        )}
        {efforts.map((word) => (
          <option key={word} value={word}>
            {word}
          </option>
        ))}
      </select>
    );
  };
  const none = <p class="quiet area-none">This model has no effort to set.</p>;

  const pickers = (role: Role, part?: Part) => {
    const isSubagents = role === "subagents";
    const effort = effortOf(role, undefined, part);
    return (
      <>
        {(!isSubagents || offers?.subagent_model !== false) && (
          <Field label="Model">{modelOf(role, undefined, part)}</Field>
        )}
        {(!isSubagents || offers?.subagent_effort !== false) &&
          (effort ? <Field label="Effort">{effort}</Field> : none)}
      </>
    );
  };
  const levels = area.rows.length > 1;
  const unset = levels && area.rows.some(({ role }) => !lookUp(set, worksite, name, role).model);

  const isOpen = ({ role }: Part) => isSet(mine[role]) || opened.includes(role);
  const closed = parts.filter((part) => !isOpen(part));
  return (
    <>
      <div class="area-fields">
        <EngineField
          label="Engine"
          unset={worksite ? `As everywhere: ${everywhere}` : first}
          value={worksite ? (set.worksite_engines[worksite]?.[area.name] ?? null) : name}
          engines={engines}
          onChange={setEngine}
          always={!worksite}
        />
        {!levels && area.rows.map(({ role }) => pickers(role))}
      </div>
      {levels && (
        <div class="levels">
          <span class="field-label levels-level">Level</span>
          <span class="field-label">Model</span>
          <span class="field-label">Effort</span>
          {area.rows.map(({ role, name: level }) => (
            <Fragment key={role}>
              <span class="levels-name">{level}</span>
              <span class="field">{modelOf(role, `${level} model`)}</span>
              <span class="field">{effortOf(role, `${level} effort`) ?? none}</span>
            </Fragment>
          ))}
        </div>
      )}
      {unset && <p class="quiet">A level without a model uses the one that {name} is set to.</p>}
      {engine?.problem && <p class="failure">Not ready: {engine.problem}</p>}
      {offers?.models_problem && <p class="failure">{offers.models_problem}</p>}
      {parts.filter(isOpen).map((part) => (
        <fieldset key={part.role} class="area-part">
          <legend>{part.name}</legend>
          <div class="area-fields">
            {pickers(part.role, part)}
            <button
              type="button"
              class="link"
              aria-label={`${part.name}: ${part.same}`}
              onClick={() => {
                setOpened((held) => held.filter((role) => role !== part.role));
                setModel(part.role, { model: null, effort: null });
              }}
            >
              {part.same}
            </button>
          </div>
          {part.role === "subagents" && (
            <SharedSubagents set={set} {...{ worksite, area, first }} />
          )}
        </fieldset>
      ))}
      {worksite &&
        closed
          .filter(({ role }) => isSet(all[role]))
          .map(({ role, name: who }) => (
            <p key={role} class="quiet">
              {who} stay as they are everywhere: {inWords(engine, all[role])}.
            </p>
          ))}
      {closed.length > 0 && (
        <p class="area-apart">
          <span class="quiet">Use another model for:</span>
          {closed.map(({ role, name: who }) => (
            <button
              key={role}
              type="button"
              class="chip"
              onClick={() => setOpened((held) => [...held, role])}
            >
              {who}
            </button>
          ))}
        </p>
      )}
      {shared && isSet(lookUp(set, worksite, name, "subagents")) && (
        <p class="quiet">Its subagents use what is set under Jobs, since both work with {name}.</p>
      )}
    </>
  );
}

function SharedSubagents({
  set,
  worksite,
  area,
  first,
}: {
  set: Chosen;
  worksite: WorksiteKey | null;
  area: Area;
  first: string;
}) {
  const foreman = engineOf(set, worksite, "foreman", first);
  if (area.name !== "operator" || foreman !== engineOf(set, worksite, "operator", first)) {
    return null;
  }
  return <p class="quiet">The Foreman's subagents use this too, since both work with {foreman}.</p>;
}
