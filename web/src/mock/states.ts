import type { ModelChoice, ModelsChoice, OpenSettings } from "../wire";
import { NOBODY, NOTHING } from "./choices";

type State = Pick<
  OpenSettings,
  "engines" | "models" | "worksite_engines" | "worksite_models" | "copies"
>;
const on = (model: string, effort: string | null): ModelChoice => ({ model, effort });
const models = (some: Partial<ModelsChoice>): ModelsChoice => ({ ...NOTHING, ...some });

const none: State = {
  engines: NOBODY,
  models: {},
  worksite_engines: {},
  worksite_models: {},
  copies: {},
};
const one: State = {
  ...none,
  engines: { foreman: "first", operator: "first", checker: "first" },
  models: {
    first: models({
      foreman: on("maker/large", "high"),
      job_high: on("maker/large", "high"),
      job_default: on("maker/small", "medium"),
      job_low: on("other/quick", null),
      checker: on("maker/large", "medium"),
    }),
  },
};
const deep = { job_high: on("deep", "max"), job_default: on("deep", "high") };
const swift = on("swift", "low");
const two: State = {
  ...one,
  engines: { foreman: "first", operator: "second", checker: "first" },
  models: { ...one.models, second: models({ ...deep, job_low: swift }) },
};

/** What the made-up settings can be put to, to look at the page in each state. */
export const STATES: [string, State][] = [
  ["Nothing set", none],
  ["One engine", one],
  ["Two engines", two],
  ["Low not set", { ...two, models: { ...two.models, second: models(deep) } }],
  [
    "A worksite differs",
    {
      ...two,
      worksite_engines: { "/work/field-notes": { ...NOBODY, operator: "first" } },
      worksite_models: {
        "/work/field-notes": {
          first: models({ job_default: on("maker/small", "low") }),
        },
      },
    },
  ],
];
