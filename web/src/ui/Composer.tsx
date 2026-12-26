import { useEffect, useRef, useState } from "preact/hooks";
import { api } from "../data";
import { type Draft, isEmpty, newKey, useDraft } from "../drafts";
import { whyNot } from "../files";
import type { Attachment, AttachmentId } from "../wire";
import { Attachments } from "./Attachments";
import { AttachIcon, SendIcon } from "./icons";

interface ComposerProps {
  /** Names the draft. One for each thing that can be written to. */
  draft: string;
  label: string;
  /** Whether to write in it right away, where a press has just opened it. */
  focused?: boolean;
  /** Rejects with an error whose message can be shown as it is. */
  onSend: (text: string, key: string, files: AttachmentId[]) => Promise<void>;
}

/** Another draft is another composer, so nothing typed for one conversation can end up in the next. */
export function Composer(props: ComposerProps) {
  return <DraftComposer key={props.draft} {...props} />;
}

function DraftComposer({ draft: name, label, focused = false, onSend }: ComposerProps) {
  const [draft, keepDraft] = useDraft(name);
  // Files arrive while somebody types, so what is changed is always the newest draft.
  const latest = useRef(draft);
  latest.current = draft;
  const setDraft = (next: Draft) => {
    latest.current = next;
    keepDraft(next);
  };
  /** Changing anything makes it another post, so the key goes. */
  const change = (changed: Partial<Draft>) => {
    const { text, files } = { ...latest.current, ...changed };
    setDraft({ text, ...(files?.length && { files }) });
  };
  const { files = [] } = draft;
  const [coming, setComing] = useState<string[]>([]);
  const [over, setOver] = useState(false);
  const picker = useRef<HTMLInputElement>(null);
  const [sending, setSending] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const busy = useRef(false);
  const box = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    if (focused) box.current?.focus();
  }, [focused]);
  const waits = coming.length > 0;
  const empty = isEmpty(draft);

  async function add(chosen: FileList | null | undefined) {
    if (!chosen?.length || busy.current) return;
    setFailure(null);
    const good: File[] = [];
    for (const file of chosen) {
      const already = (latest.current.files?.length ?? 0) + coming.length + good.length;
      const why = whyNot(file, already);
      if (why) setFailure(why);
      else good.push(file);
    }
    setComing((now) => [...now, ...good.map((file) => file.name)]);
    // One after the other, so they stay in the order they were chosen in.
    for (const file of good) {
      try {
        const kept: Attachment = await api.sendFile(file);
        change({ files: [...(latest.current.files ?? []), kept] });
      } catch (error) {
        const why = error instanceof Error ? error.message : "Try again.";
        setFailure(`${file.name} was not sent. ${why}`);
      }
      setComing((now) => now.toSpliced(now.indexOf(file.name), 1));
    }
  }

  async function send() {
    if (busy.current || waits || empty) return;
    busy.current = true;
    setSending(true);
    setFailure(null);
    const sent = { ...draft, key: draft.key ?? newKey() };
    // Before sending, so that a reload in the middle still knows the key.
    setDraft(sent);
    try {
      await onSend(
        sent.text,
        sent.key,
        files.map((file) => file.id),
      );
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
      class={over ? "composer over" : "composer"}
      aria-busy={waits}
      onDragOver={(event) => {
        if (!event.dataTransfer?.types.includes("Files")) return;
        event.preventDefault();
        setOver(true);
      }}
      onDragLeave={() => setOver(false)}
      onDrop={(event) => {
        if (!event.dataTransfer?.types.includes("Files")) return;
        event.preventDefault();
        setOver(false);
        void add(event.dataTransfer.files);
      }}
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
      <Attachments
        files={files}
        coming={coming}
        onRemove={(id) => change({ files: files.filter((file) => file.id !== id) })}
      />
      <div class="composer-box">
        <button
          type="button"
          class="composer-attach"
          aria-label="Attach files"
          title="Attach files"
          disabled={sending}
          onClick={() => picker.current?.click()}
        >
          <AttachIcon />
        </button>
        <input
          ref={picker}
          type="file"
          aria-label="Files to attach"
          multiple
          hidden
          onChange={(event) => {
            const { currentTarget } = event;
            void add(currentTarget.files);
            // The same file can be chosen again after it was taken out.
            currentTarget.value = "";
          }}
        />
        <textarea
          ref={box}
          aria-label={label}
          placeholder={label}
          rows={1}
          value={draft.text}
          readOnly={sending}
          onInput={(event) => change({ text: event.currentTarget.value })}
          onPaste={(event) => {
            if (!event.clipboardData?.files.length) return;
            event.preventDefault();
            void add(event.clipboardData.files);
          }}
          onKeyDown={onKeyDown}
        />
        <button
          type="submit"
          class="composer-send"
          aria-label="Send"
          disabled={sending || waits || empty}
        >
          <SendIcon />
        </button>
      </div>
    </form>
  );
}
