import { useEffect, useState } from "preact/hooks";
import { api, cache, queries, signOut, useQuery } from "../data";
import { useFolded } from "../folded";
import { go, hrefTo } from "../route";
import { Unread } from "../ui/bits";
import { Failure, Field, FormDialog, useSending } from "../ui/Dialog";
import { FoldIcon } from "../ui/icons";
import { Loaded } from "../ui/Loaded";
import { Page, Split } from "../ui/Shell";
import type { Conversation, Place } from "../wire";
import { GENERAL, inCategory, personName } from "../words";
import { FromTheEnd, PostComposer, Posts } from "./Conversation";
import { DockLine } from "./DockLine";
import { AddPlaceDialog } from "./places";
import { TicketPage } from "./Ticket";

const LIST = hrefTo({ view: "channels", conversation: null });
const SHOWN_TICKETS = 8;

export function ChannelsView({ conversation }: { conversation: number | null }) {
  return (
    <Split name="Conversations" list={<Sidebar open={conversation} />}>
      {conversation && <OpenConversation key={conversation} id={conversation} />}
    </Split>
  );
}

function Sidebar({ open }: { open: number | null }) {
  const [archived, setArchived] = useState(false);
  const [adding, setAdding] = useState(false);
  const places = useQuery(queries.places());
  const conversations = useQuery(queries.conversations(archived));
  const leaving = useSending(signOut);

  return (
    <div class="sidebar">
      <h1 class="sidebar-title">Channels</h1>
      <Loaded answer={places}>
        {(held) => (
          <Loaded answer={conversations}>
            {(all) => (
              <>
                {held.places.length === 0 && (
                  <p class="quiet">Add a place to start: a repository, or a folder in one.</p>
                )}
                {held.places.map((place) => (
                  <PlaceGroup
                    key={place.key}
                    place={place}
                    open={open}
                    conversations={all.conversations.filter((one) => one.place === place.key)}
                  />
                ))}
              </>
            )}
          </Loaded>
        )}
      </Loaded>
      <div class="sidebar-foot">
        <button type="button" class="link" onClick={() => setAdding(true)}>
          Add a place
        </button>
        <label>
          <input
            type="checkbox"
            checked={archived}
            onChange={(event) => setArchived(event.currentTarget.checked)}
          />{" "}
          Show archived channels
        </label>
        <button type="button" class="link" onClick={() => void leaving.send()}>
          Sign out
        </button>
        <Failure message={leaving.failure} />
      </div>
      {adding && <AddPlaceDialog onClose={() => setAdding(false)} />}
    </div>
  );
}

function PlaceGroup({
  place,
  conversations,
  open,
}: {
  place: Place;
  conversations: Conversation[];
  open: number | null;
}) {
  const [opening, setOpening] = useState(false);
  const [everything, setEverything] = useState(false);
  const [folded, setFolded] = useFolded(place.key);
  const { channels, tickets, directs } = inCategory(conversations);
  const short = tickets.filter(
    (one, index) => everything || index < SHOWN_TICKETS || one.unread > 0 || one.id === open,
  );
  // What is new or open stays in sight, also in a folded category.
  const shown = (all: Conversation[]) =>
    folded ? all.filter((one) => one.unread > 0 || one.id === open) : all;

  return (
    <section class="place-group" aria-label={place.label}>
      <header>
        <h2 title={place.key}>
          <button
            type="button"
            class="category"
            aria-expanded={!folded}
            onClick={() => setFolded(!folded)}
          >
            <FoldIcon />
            <span>{place.label}</span>
          </button>
        </h2>
        <button
          type="button"
          class="icon-button"
          aria-label={`Open a channel in ${place.label}`}
          onClick={() => setOpening(true)}
        >
          +
        </button>
      </header>
      <Rows name="Channels" conversations={shown(channels)} open={open} />
      <Rows name="Tickets" titled conversations={shown(short)} open={open} />
      {!folded && short.length < tickets.length && (
        <button type="button" class="link" onClick={() => setEverything(true)}>
          Show {tickets.length - short.length} more tickets
        </button>
      )}
      <Rows name="Direct lines" titled conversations={shown(directs)} open={open} />
      {opening && <OpenChannelDialog place={place} onClose={() => setOpening(false)} />}
    </section>
  );
}

function Rows({
  name,
  titled = false,
  conversations,
  open,
}: {
  name: string;
  /** Whether the name stands above them. The channels need none. */
  titled?: boolean;
  conversations: Conversation[];
  open: number | null;
}) {
  if (conversations.length === 0) return null;
  return (
    <>
      {titled && <h3>{name}</h3>}
      <ul aria-label={name}>
        {conversations.map((one) => (
          <li key={one.id}>
            <a
              href={hrefTo({ view: "channels", conversation: one.id })}
              class={one.unread > 0 ? "row has-unread" : "row"}
              aria-current={one.id === open ? "page" : undefined}
            >
              <span class="row-mark">{rowMark(one)}</span>
              <span class="row-name">{rowName(one)}</span>
              {one.kind === "channel" && one.archived_at !== null && (
                <span class="quiet">archived</span>
              )}
              <Unread count={one.unread} />
            </a>
          </li>
        ))}
      </ul>
    </>
  );
}

function rowMark(one: Conversation): string {
  if (one.kind === "ticket") return `#${one.number}`;
  return one.kind === "channel" ? "#" : "@";
}

function rowName(one: Conversation): string {
  if (one.kind === "ticket") return one.title;
  return one.kind === "channel" ? one.name : personName(one.agent);
}

function OpenChannelDialog({ place, onClose }: { place: Place; onClose: () => void }) {
  const [name, setName] = useState("");
  return (
    <FormDialog
      title={`Open a channel in ${place.label}`}
      submit="Open"
      onClose={onClose}
      onSubmit={async () => {
        const channel = await api.openChannel({ place: place.key, name });
        go({ view: "channels", conversation: channel.id });
      }}
    >
      <Field label="Name">
        <input
          required
          value={name}
          autocomplete="off"
          onInput={(event) => setName(event.currentTarget.value)}
        />
      </Field>
    </FormDialog>
  );
}

function OpenConversation({ id }: { id: number }) {
  const answer = useQuery(queries.posts(id));
  const conversation = answer.data?.conversation;
  if (conversation?.kind === "ticket") {
    return <TicketPage place={conversation.place} number={conversation.number} back={LIST} />;
  }
  if (conversation?.kind === "channel") return <Channel conversation={conversation} />;
  if (conversation?.kind === "direct") return <DirectLine conversation={conversation} />;
  return (
    <Page title="Conversation" back={LIST}>
      <Loaded answer={answer}>{() => null}</Loaded>
    </Page>
  );
}

type ChannelConversation = Extract<Conversation, { kind: "channel" }>;

function Channel({ conversation }: { conversation: ChannelConversation }) {
  const { id, name } = conversation;
  const archived = conversation.archived_at !== null;
  const archiving = useSending(async () => {
    await api.editChannel(id, { archived: !archived });
    cache.again(queries.posts(id).path);
  });

  useEffect(() => {
    document.title = `#${name} · Boathouse`;
  }, [name]);

  const button = (words: string) => (
    <button
      type="button"
      class="button"
      disabled={archiving.sending}
      onClick={() => void archiving.send()}
    >
      {words}
    </button>
  );

  return (
    <Page
      title={`#${name}`}
      back={LIST}
      // Every place keeps its general channel.
      tools={!archived && name !== GENERAL && button("Archive")}
      scrolls={false}
      foot={
        <>
          <Failure message={archiving.failure} />
          {archived ? (
            <p class="archived">
              This channel is archived and takes no posts. {button("Open it again")}
            </p>
          ) : (
            <>
              <DockLine place={conversation.place} />
              <PostComposer
                id={id}
                label={`Write in #${name}`}
                mentions={{ place: conversation.place, where: "channel" }}
              />
            </>
          )}
        </>
      }
    >
      <FromTheEnd>
        <Posts id={id} />
      </FromTheEnd>
    </Page>
  );
}

function DirectLine({ conversation }: { conversation: Extract<Conversation, { kind: "direct" }> }) {
  const { id, agent } = conversation;
  const name = personName(agent);

  useEffect(() => {
    document.title = `${name} · Boathouse`;
  }, [name]);

  return (
    <Page
      title={name}
      back={LIST}
      scrolls={false}
      foot={<PostComposer id={id} label={`Write to ${name}`} />}
    >
      <FromTheEnd>
        <Posts id={id} />
      </FromTheEnd>
    </Page>
  );
}
