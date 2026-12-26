import { useState } from "preact/hooks";
import "./look.css";

// How the app looks in this browser. A phone and a desktop want different values, so the file does not hold it.

const TEXT = ["Small", "Normal", "Large", "Larger"];
const ROOM = ["Tight", "Normal", "Roomy"];
type Name = "text" | "room";

function read(name: Name, steps: string[]): string {
  try {
    const held = localStorage.getItem(`hopper:${name}`);
    return held && steps.includes(held) ? held : "Normal";
  } catch {
    return "Normal";
  }
}

/** Before the first paint, so that nothing jumps. */
export function applyLook(): void {
  document.documentElement.dataset.text = read("text", TEXT);
  document.documentElement.dataset.room = read("room", ROOM);
}

export function Look() {
  return (
    <section class="settings-group area" aria-labelledby="settings-look">
      <h2 id="settings-look">Look</h2>
      <p class="quiet">Only in this browser, so a phone can differ. It counts at once.</p>
      <Steps name="text" label="Text size" steps={TEXT} />
      <Steps name="room" label="Spacing" steps={ROOM} />
    </section>
  );
}

function Steps({ name, label, steps }: { name: Name; label: string; steps: string[] }) {
  const [now, setNow] = useState(() => read(name, steps));
  return (
    <fieldset class="look-steps">
      <legend>{label}</legend>
      <div class="chips">
        {steps.map((step) => (
          <button
            key={step}
            type="button"
            class="chip"
            aria-pressed={step === now}
            onClick={() => {
              setNow(step);
              document.documentElement.dataset[name] = step;
              try {
                localStorage.setItem(`hopper:${name}`, step);
              } catch {
                // It stays as it is on this page.
              }
            }}
          >
            {step}
          </button>
        ))}
      </div>
    </fieldset>
  );
}
