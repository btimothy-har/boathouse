import type { Answer } from "../data";
import { Field } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import type { EnginesResponse } from "../wire";

/** Which engine works in a role. */
export function EngineField({
  label,
  unset,
  value,
  engines,
  onChange,
}: {
  label: string;
  /** What it means to choose none, or null where one is always chosen. */
  unset: string | null;
  value: string | null;
  engines: EnginesResponse | undefined;
  onChange: (engine: string | null) => void;
}) {
  const known = engines?.engines ?? [];
  const isKnown = known.some(({ name }) => name === value);
  return (
    <Field label={label}>
      <select value={value ?? ""} onChange={(event) => onChange(event.currentTarget.value || null)}>
        {unset !== null && <option value="">{unset}</option>}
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
export function EngineList({ engines }: { engines: Answer<EnginesResponse> }) {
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
