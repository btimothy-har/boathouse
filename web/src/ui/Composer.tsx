import { useRef, useState } from "preact/hooks";
import { newKey, useDraft } from "../drafts";
import type { AgentId } from "../wire";
import { type AgentPerson, personName } from "../words";
import { SendIcon } from "./icons";

interface ComposerProps {
  /** Names the draft. One for each thing that can be written to. */
  draft: string;
  label: string;
  /** Rejects with an error whose message can be shown as it is. */
  onSend: (text: string, key: string, mentions: AgentId[]) => Promise<void>;
  /** The agents that can be told of what is written. */
  agents?: readonly AgentPerson[];
}

/** Another draft is another composer, so nothing typed for one conversation can end up in the next. */
export function Composer(props: ComposerProps) {
  return <DraftComposer key={props.draft} {...props} />;
}

function DraftComposer({ draft: name, label, onSend, agents = [] }: ComposerProps) {
  const [draft, setDraft] = useDraft(name);
  const [sending, setSending] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const busy = useRef(false);
  const mentions = draft.mentions ?? [];
  const empty = draft.text.trim() === "";

  async function send() {
    if (busy.current || empty) return;
    busy.current = true;
    setSending(true);
    setFailure(null);
    const sent = { ...draft, key: draft.key ?? newKey() };
    // Before sending, so that a reload in the middle still knows the key.
    setDraft(sent);
    try {
      await onSend(sent.text, sent.key, mentions);
      setDraft({ text: "" });
    } catch (error) {
      setFailure(error instanceof Error ? error.message : "That could not be sent. Try again.");
    } finally {
      busy.current = false;
      setSending(false);
    }
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.key !== "Enter" || event.isComposing) return;
    const withModifier = event.metaKey || event.ctrlKey;
    // A phone's keyboard has no Shift+Enter, so there Enter starts a new line and the button sends.
    const touch = matchMedia("(pointer: coarse)").matches;
    if (withModifier || (!event.shiftKey && !touch)) {
      event.preventDefault();
      void send();
    }
  }

  return (
    <form
      class="composer"
      onSubmit={(event) => {
        event.preventDefault();
        void send();
      }}
    >
      {failure && (
        <p class="composer-failure" role="alert">
          {failure}
        </p>
      )}
      <Mentions
        agents={agents}
        chosen={mentions}
        disabled={sending}
        onChange={(next) =>
          setDraft({ text: draft.text, ...(next.length > 0 && { mentions: next }) })
        }
      />
      <div class="composer-box">
        <textarea
          aria-label={label}
          placeholder={label}
          rows={1}
          value={draft.text}
          readOnly={sending}
          onInput={(event) => {
            const { key: _, ...rest } = draft;
            setDraft({ ...rest, text: event.currentTarget.value });
          }}
          onKeyDown={onKeyDown}
        />
        <button type="submit" class="composer-send" aria-label="Send" disabled={sending || empty}>
          <SendIcon />
        </button>
      </div>
    </form>
  );
}

function Mentions({
  agents,
  chosen,
  disabled,
  onChange,
}: {
  agents: readonly AgentPerson[];
  chosen: AgentId[];
  disabled: boolean;
  onChange: (chosen: AgentId[]) => void;
}) {
  // One that left since it was chosen stays in sight, so that it can be taken out again.
  const gone = chosen.filter((id) => !agents.some((agent) => agent.agent_id === id));
  const offered = [
    ...agents.map((agent) => ({ id: agent.agent_id, name: personName(agent) })),
    ...gone.map((id) => ({ id, name: "An agent that is not here" })),
  ];
  if (offered.length === 0) return null;
  const names = offered.filter(({ id }) => chosen.includes(id)).map(({ name }) => name);

  return (
    <details class="mentions">
      <summary>{names.length > 0 ? `Telling ${names.join(", ")}` : "Tell an agent"}</summary>
      <fieldset aria-label="Agents to tell" disabled={disabled}>
        {offered.map(({ id, name }) => (
          <label key={id}>
            <input
              type="checkbox"
              checked={chosen.includes(id)}
              onChange={(event) =>
                onChange(
                  event.currentTarget.checked
                    ? [...chosen, id]
                    : chosen.filter((other) => other !== id),
                )
              }
            />{" "}
            {name}
          </label>
        ))}
      </fieldset>
    </details>
  );
}
