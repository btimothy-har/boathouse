import { useState } from "preact/hooks";
import { api, cache, queries } from "../data";
import { ActionButton } from "../ui/Dialog";
import type { Conversation } from "../wire";
import { GENERAL } from "../words";

export type ArchivePlace = "bar" | "list";
const KEY = "hopper:mock-archive";

export function useArchivePlace(): [ArchivePlace, (place: ArchivePlace) => void] {
  const [place, setPlace] = useState<ArchivePlace>(() =>
    localStorage.getItem(KEY) === "list" ? "list" : "bar",
  );
  return [
    place,
    (next) => {
      setPlace(next);
      localStorage.setItem(KEY, next);
    },
  ];
}

/** For the mock alone: where Archive stands now, and where it could go. */
export function ArchiveSwitch({
  place,
  onChange,
}: {
  place: ArchivePlace;
  onChange: (place: ArchivePlace) => void;
}) {
  const choice = (name: ArchivePlace, words: string) => (
    <button type="button" class="chip" aria-pressed={place === name} onClick={() => onChange(name)}>
      {words}
    </button>
  );
  return (
    <div class="archive-switch">
      <strong>Mock: Archive is</strong>
      {choice("bar", "in the top bar")}
      {choice("list", "in this list")}
    </div>
  );
}

/** What is seldom done with a channel, out of sight on its row until somebody asks for it. */
export function ChannelMore({ channel }: { channel: Extract<Conversation, { kind: "channel" }> }) {
  const [open, setOpen] = useState(false);
  const { id, name } = channel;
  // Every worksite keeps its general channel.
  if (name === GENERAL) return <span class="channel-more-none" />;
  const archived = channel.archived_at !== null;
  return (
    <>
      <button
        type="button"
        class="icon-button channel-more"
        aria-label={`More for #${name}`}
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        ⋯
      </button>
      {open && (
        <div class="channel-seldom">
          <ActionButton
            name={archived ? `Open #${name} again` : `Archive #${name}`}
            look="button small"
            action={async () => {
              await api.editChannel(id, { archived: !archived });
              cache.again(queries.posts(id).path);
              setOpen(false);
            }}
          />
          {!archived && <p class="quiet">It takes no more posts. You can open it again.</p>}
        </div>
      )}
    </>
  );
}
