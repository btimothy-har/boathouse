// What a role works with, and where that comes from. For the mock of the settings page.
import type {
  EngineChoice,
  EngineState,
  ModelChoice,
  ModelsChoice,
  OpenSettings,
  WorksiteKey,
} from "../wire";

export type Role = keyof ModelsChoice;
export type AreaName = keyof EngineChoice;
export type Chosen = Pick<
  OpenSettings,
  "engines" | "models" | "worksite_engines" | "worksite_models"
>;

/** Something in an area that uses the area's model until it is set apart. */
export interface Part {
  role: Role;
  name: string;
  /** What it does while it is not set apart. */
  same: string;
}
export interface Area {
  name: AreaName;
  title: string;
  lead: string;
  role: Role;
  parts: Part[];
}

const SUBAGENTS: Part = { role: "subagents", name: "Subagents", same: "Chosen by the agent" };
export const AREAS: Area[] = [
  {
    name: "foreman",
    title: "Foreman",
    lead: "Talks with you, and hands out the tickets.",
    role: "foreman",
    parts: [{ role: "summary", name: "Channel summaries", same: "Same as the Foreman" }, SUBAGENTS],
  },
  {
    name: "operator",
    title: "Jobs",
    lead: "Do the work on the tickets. The Foreman may mark a Job as high or low, for hard or light work.",
    role: "job_default",
    parts: [
      { role: "job_high", name: "High Jobs", same: "Same as other Jobs" },
      { role: "job_low", name: "Low Jobs", same: "Same as other Jobs" },
      SUBAGENTS,
    ],
  },
  {
    name: "checker",
    title: "Checker",
    lead: "Checks what a Job did.",
    role: "checker",
    parts: [],
  },
];

const UNSET: ModelChoice = { model: null, effort: null };
export const NOTHING: ModelsChoice = {
  foreman: UNSET,
  job_high: UNSET,
  job_default: UNSET,
  job_low: UNSET,
  checker: UNSET,
  summary: UNSET,
  subagents: UNSET,
};
export const NOBODY: EngineChoice = { foreman: null, operator: null, checker: null };

export const isSet = ({ model, effort }: ModelChoice) => model !== null || effort !== null;

/** Whose model a part takes while it has none. Today the server has `job_low` here for a summary. */
export const behind = (role: Role): Role | null => {
  if (role === "job_high" || role === "job_low") return "job_default";
  return role === "summary" ? "foreman" : null;
};

export const engineOf = (
  set: Chosen,
  worksite: WorksiteKey | null,
  area: AreaName,
  first: string,
) => (worksite && set.worksite_engines[worksite]?.[area]) || set.engines[area] || first;

/** What is set for a role on an engine: for the worksite, for all, and then the same for the role behind it. */
export function lookUp(
  set: Chosen,
  worksite: WorksiteKey | null,
  engine: string,
  role: Role,
): ModelChoice {
  const here = (worksite && set.worksite_models[worksite]?.[engine]) || NOTHING;
  const all = set.models[engine] ?? NOTHING;
  const next = behind(role);
  const rest = next ? lookUp(set, worksite, engine, next) : UNSET;
  return {
    model: here[role].model ?? all[role].model ?? rest.model,
    effort: here[role].effort ?? all[role].effort ?? rest.effort,
  };
}

/** Subagents have one model for each engine. Where Jobs and the Foreman share an engine, it stands with the Jobs. */
export function partsOf(set: Chosen, worksite: WorksiteKey | null, area: Area, first: string) {
  const shared =
    area.name === "foreman" &&
    engineOf(set, worksite, "foreman", first) === engineOf(set, worksite, "operator", first);
  return { shared, parts: area.parts.filter((part) => !shared || part !== SUBAGENTS) };
}

/** Whether a worksite has something of its own in an area that counts now. */
export function isApart(set: Chosen, worksite: WorksiteKey, area: Area, first: string) {
  if (set.worksite_engines[worksite]?.[area.name]) return true;
  const here = set.worksite_models[worksite]?.[engineOf(set, worksite, area.name, first)];
  const { parts } = partsOf(set, worksite, area, first);
  return !!here && [area, ...parts].some(({ role }) => isSet(here[role]));
}

/** A choice in words, such as "Large, high effort". */
export function inWords(engine: EngineState | undefined, { model, effort }: ModelChoice) {
  const label = engine?.offers?.models.find(({ name }) => name === model)?.label ?? model;
  return [label, effort && `${effort} effort`].filter(Boolean).join(", ");
}

/** What a worksite has of its own in an area that counts now, each with its name and in words. */
export function ownInWords(
  set: Chosen,
  worksite: WorksiteKey,
  area: Area,
  engines: EngineState[],
): { name: string; own: string; usual: string | null }[] {
  const first = engines[0]?.name ?? "";
  if (!isApart(set, worksite, area, first)) return [];
  const name = engineOf(set, worksite, area.name, first);
  const engine = engines.find((one) => one.name === name);
  const here = set.worksite_models[worksite]?.[name] ?? NOTHING;
  const own = areaInWords(set, worksite, area, engines);
  const usual = areaInWords(set, null, area, engines);
  const parts = partsOf(set, worksite, area, first).parts.filter(({ role }) => isSet(here[role]));
  return [
    ...(own === usual ? [] : [{ name: area.title, own, usual }]),
    ...parts.map((part) => ({
      name: part.name,
      own: inWords(engine, lookUp(set, worksite, name, part.role)),
      usual: null,
    })),
  ];
}

/** All that an area comes to, such as "second, Deep, high effort". */
export function areaInWords(
  set: Chosen,
  worksite: WorksiteKey | null,
  area: Area,
  engines: EngineState[],
) {
  const name = engineOf(set, worksite, area.name, engines[0]?.name ?? "");
  const engine = engines.find((one) => one.name === name);
  return [name, inWords(engine, lookUp(set, worksite, name, area.role))].filter(Boolean).join(", ");
}

/** Why a check may be weaker than it could be, or null when another model does it. */
export function weakCheck(set: Chosen, worksite: WorksiteKey | null, first: string): string | null {
  const engine = engineOf(set, worksite, "checker", first);
  if (engine !== engineOf(set, worksite, "operator", first)) return null;
  const checker = lookUp(set, worksite, engine, "checker").model;
  const jobs = (["job_default", "job_high", "job_low"] as const).map(
    (role) => [role, lookUp(set, worksite, engine, role).model] as const,
  );
  const same = jobs.find(([, model]) => model === checker)?.[0];
  if (same) {
    const who = { job_default: "Jobs", job_high: "High Jobs", job_low: "Low Jobs" }[same];
    return `${who} use this model too. A model that checks its own work misses more, so choose another one here.`;
  }
  if (checker && jobs.every(([, model]) => model)) return null;
  return "This may be the model that the Jobs use, since one of the two is not chosen. A model that checks its own work misses more.";
}
