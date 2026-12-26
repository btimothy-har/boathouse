import { useCallback, useState } from "preact/hooks";
import { api } from "../data";
import { POLL, usePolling } from "../polling";
import { Failure } from "../ui/Dialog";
import type { AgentId, TerminalKey } from "../wire";
import { whyOf } from "../words";

const KEYS: [TerminalKey, string, string][] = [
  ["enter", "Enter", "Enter"],
  ["escape", "Esc", "Escape"],
  ["up", "↑", "Up"],
  ["down", "↓", "Down"],
  ["left", "←", "Left"],
  ["right", "→", "Right"],
];

/** The screen of an agent, with the few keys that get it past a question. */
export function Terminal({ id }: { id: AgentId }) {
  const [text, setText] = useState<string | null>(null);
  const read = useCallback(
    async (stopped: () => boolean) => {
      const screen = await api.screen(id);
      if (!stopped()) setText(screen.text);
      return POLL;
    },
    [id],
  );
  const failure = usePolling(read);
  const [refused, setRefused] = useState<string | null>(null);

  async function press(wanted: TerminalKey) {
    setRefused(null);
    try {
      await api.pressKey(id, { key: wanted });
      setText((await api.screen(id)).text);
    } catch (error) {
      setRefused(whyOf(error, "That key was not pressed."));
    }
  }

  return (
    <div class="session-body">
      <Failure message={failure} />
      {text === null && !failure && <p class="loading">Loading…</p>}
      {/* biome-ignore lint/a11y/noNoninteractiveTabindex: it scrolls, so a keyboard has to reach it */}
      <section class="screen" aria-label="Terminal screen" tabIndex={0}>
        <pre>{text}</pre>
      </section>
      <div class="buttons keys">
        {KEYS.map(([name, label, spoken]) => (
          <button
            key={name}
            type="button"
            class="button"
            aria-label={`Press ${spoken}`}
            onClick={() => void press(name)}
          >
            {label}
          </button>
        ))}
      </div>
      <Failure message={refused} />
    </div>
  );
}
