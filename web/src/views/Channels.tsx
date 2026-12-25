import { useEffect, useState } from "preact/hooks";
import { api, cache, queries, signOut, useQuery } from "../data";
import { useFolded } from "../folded";
import { go, hrefTo, parseRoute, type Route } from "../route";
import { Unread } from "../ui/bits";
import { Failure, Field, FormDialog, useSending } from "../ui/Dialog";
import { useEscape } from "../ui/escape";
import { FoldIcon } from "../ui/icons";
import { Loaded } from "../ui/Loaded";
import { Page, Split } from "../ui/Shell";
import { useTitle } from "../ui/title";
import type { Conversation, Worksite, WorksiteKey } from "../wire";
import { agentId, channelsIn, GENERAL } from "../words";
import { FromTheEnd, PostComposer, Posts } from "./Conversation";
import { bringOnline, isOffline, Presence, useForeman } from "./Foreman";
import { SessionPage } from "./Session";
import { TicketPage } from "./Ticket";
import { AddPlaceDialog, ByWorksite, WorksiteMark } from "./worksites";

const LIST = hrefTo({ view: "channels", conversation: null });

type OpenTicket = NonNullable<Extract<Route, { view: "channels" }>["ticket"]>;

export function ChannelsView({
  conversation,
  ticket = null,
}: {
  conversation: number | null;
  ticket?: OpenTicket | null;
}) {
  useTitle(conversation ? null : "Channels");
  const back = hrefTo({ view: "channels", conversation });
  useEscape(ticket && back);

  /** A link to a ticket opens it beside the conversation, which stays as it is. In a new tab it is on the board. */
  const beside = (event: MouseEvent) => {
    if (!conversation || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey) {
      return;
    }
    const link = event.target instanceof Element && event.target.closest("a");
    if (!link) return;
    const route = parseRoute(link.hash);
    if (route.view !== "ticket" || link.origin !== location.origin) return;
    event.preventDefault();
    const { worksite, number } = route;
    go({ view: "channels", conversation, ticket: { worksite, number } });
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: it only changes where the links inside lead
    // biome-ignore lint/a11y/useKeyWithClickEvents: a key on a link is a click
    <div class={ticket ? "channels-split open" : "channels-split"} onClick={beside}>
      <Split name="Conversations" list={<Sidebar open={conversation} />}>
        {conversation && <OpenConversation key={conversation} id={conversation} />}
      </Split>
      {ticket && (
        <div class="board-ticket">
          <TicketPage key={`${ticket.number} ${ticket.worksite}`} {...ticket} back={back} />
        </div>
      )}
    </div>
  );
}

function Sidebar({ open }: { open: number | null }) {
  const [archived, setArchived] = useState(false);
  const [adding, setAdding] = useState(false);
  const conversations = useQuery(queries.conversations(archived));
  const leaving = useSending(signOut);

  return (
    <div class="sidebar">
      <div class="sidebar-head">
        <h1 class="sidebar-title">Channels</h1>
        <button type="button" class="button small" onClick={() => setAdding(true)}>
          Add a worksite
        </button>
      </div>
      <ByWorksite
        answer={conversations}
        none="Add a worksite to start: a repository, or a folder in one."
      >
        {(worksite, all) => (
          <WorksiteGroup
            key={worksite.key}
            worksite={worksite}
            open={open}
            conversations={all.conversations.filter((one) => one.worksite === worksite.key)}
          />
        )}
      </ByWorksite>
      <div class="sidebar-foot">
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

function WorksiteGroup({
  worksite,
  conversations,
  open,
}: {
  worksite: Worksite;
  conversations: Conversation[];
  open: number | null;
}) {
  const [opening, setOpening] = useState(false);
  const [folded, setFolded] = useFolded(worksite.key);
  const foreman = useForeman(worksite.key);
  // What is new or open stays in sight, also in a folded category.
  const shown = channelsIn(conversations).filter(
    (one) => !folded || one.unread > 0 || one.id === open,
  );

  return (
    <section class="worksite-group" aria-label={worksite.label}>
      <header>
        <h2 title={worksite.key}>
          <button
            type="button"
            class="category"
            aria-expanded={!folded}
            onClick={() => setFolded(!folded)}
          >
            <FoldIcon />
            <WorksiteMark worksite={worksite.key} size="large" />
          </button>
        </h2>
        {foreman !== undefined && <Presence foreman={foreman} />}
        <button
          type="button"
          class="icon-button"
          aria-label={`Open a channel in ${worksite.label}`}
          onClick={() => setOpening(true)}
        >
          +
        </button>
      </header>
      <ul aria-label="Channels">
        {shown.map((one) => (
          <li key={one.id}>
            <a
              href={hrefTo({ view: "channels", conversation: one.id })}
              class={one.unread > 0 ? "row has-unread" : "row"}
              aria-current={one.id === open ? "page" : undefined}
            >
              <span class="row-mark">#</span>
              <span class="row-name">{one.name}</span>
              {one.archived_at !== null && <span class="quiet">archived</span>}
              <Unread count={one.unread} />
            </a>
          </li>
        ))}
      </ul>
      {opening && <OpenChannelDialog worksite={worksite} onClose={() => setOpening(false)} />}
    </section>
  );
}

function OpenChannelDialog({ worksite, onClose }: { worksite: Worksite; onClose: () => void }) {
  const [name, setName] = useState("");
  return (
    <FormDialog
      title={`Open a channel in ${worksite.label}`}
      submit="Open"
      onClose={onClose}
      onSubmit={async () => {
        const channel = await api.openChannel({ worksite: worksite.key, name });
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
    return <ToTicket worksite={conversation.worksite} number={conversation.number} />;
  }
  if (conversation?.kind === "channel") return <Channel conversation={conversation} />;
  if (conversation?.kind === "direct") return <AgentOf conversation={conversation} />;
  return (
    <Page title="Conversation" back={LIST}>
      <Loaded answer={answer}>{() => null}</Loaded>
    </Page>
  );
}

/** A ticket is talked about on its own page, whatever address led here. */
function ToTicket({ worksite, number }: { worksite: WorksiteKey; number: number }) {
  useEffect(() => {
    location.replace(hrefTo({ view: "ticket", worksite, number }));
  }, [worksite, number]);
  return null;
}

/** The app has no page for what Hopper and an agent tell each other. Its session shows all of it. */
function AgentOf({ conversation }: { conversation: Extract<Conversation, { kind: "direct" }> }) {
  const id = agentId(conversation.agent);
  return id && <SessionPage id={id} />;
}

function Channel({ conversation }: { conversation: Extract<Conversation, { kind: "channel" }> }) {
  const { id, name } = conversation;
  const archived = conversation.archived_at !== null;
  const archiving = useSending(async () => {
    await api.editChannel(id, { archived: !archived });
    cache.again(queries.posts(id).path);
  });

  const foreman = useForeman(conversation.worksite);
  const starting = useSending(async () => {
    if (foreman !== undefined && isOffline(foreman))
      await bringOnline(conversation.worksite, foreman);
  });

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
      lead={<WorksiteMark worksite={conversation.worksite} />}
      back={LIST}
      // Every worksite keeps its general channel.
      tools={
        <div class="channel-tools">
          {foreman !== undefined && <Presence foreman={foreman} />}
          {!archived && name !== GENERAL && button("Archive")}
        </div>
      }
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
              <PostComposer
                id={id}
                label={`Write in #${name}`}
                onPosted={() => void starting.send()}
              />
              <Failure
                message={
                  starting.failure &&
                  `Your message is kept, but the Foreman did not start: ${starting.failure}`
                }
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
