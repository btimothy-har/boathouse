import { useEffect, useRef, useState } from "preact/hooks";
import { newKey, useDraft } from "../drafts";
import { SendIcon } from "./icons";

interface ComposerProps {
  /** Names the draft. One for each thing that can be written to. */
  draft: string;
  label: string;
  /** Whether to write in it right away, where a press has just opened it. */
  focused?: boolean;
  /** Rejects with an error whose message can be shown as it is. */
  onSend: (text: string, key: string) => Promise<void>;
}

/** Another draft is another composer, so nothing typed for one conversation can end up in the next. */
export function Composer(props: ComposerProps) {
  return <DraftComposer key={props.draft} {...props} />;
}

function DraftComposer({ draft: name, label, focused = false, onSend }: ComposerProps) {
  const [draft, setDraft] = useDraft(name);
  const [sending, setSending] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const busy = useRef(false);
  const box = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    if (focused) box.current?.focus();
  }, [focused]);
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
      await onSend(sent.text, sent.key);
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
      <div class="composer-box">
        <textarea
          ref={box}
          aria-label={label}
          placeholder={label}
          rows={1}
          value={draft.text}
          readOnly={sending}
          onInput={(event) => setDraft({ text: event.currentTarget.value })}
          onKeyDown={onKeyDown}
        />
        <button type="submit" class="composer-send" aria-label="Send" disabled={sending || empty}>
          <SendIcon />
        </button>
      </div>
    </form>
  );
}
