// Gives subagents the model and the effort that the person set for them. Loaded only when there is something set, in a
// session and in a check alike. omp loads this file as it is.

interface Spawn {
  /** The models omp would try, in this order, each with its effort behind a colon or without one. */
  patterns: string[];
}

interface Omp {
  on(event: "before_subagent_spawn", run: (event: Spawn) => { model: string[] } | undefined): void;
}

const model = process.env.HOPPER_SUBAGENT_MODEL;
const effort = process.env.HOPPER_SUBAGENT_EFFORT;
const EFFORTS = (process.env.HOPPER_EFFORTS ?? "").split(",");

/** A model's name may have a colon of its own. */
function withoutEffort(pattern: string): string {
  const at = pattern.lastIndexOf(":");
  return at > 0 && EFFORTS.includes(pattern.slice(at + 1)) ? pattern.slice(0, at) : pattern;
}

export default function subagents(omp: Omp): void {
  omp.on("before_subagent_spawn", (event) => {
    const models = model ? [model] : event.patterns;
    if (models.length === 0) return undefined;
    return { model: effort ? models.map((one) => `${withoutEffort(one)}:${effort}`) : models };
  });
}
