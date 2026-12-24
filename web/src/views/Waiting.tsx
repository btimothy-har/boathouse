import { cache, queries, useQuery } from "../data";
import { Markdown } from "../markdown";
import { hrefTo } from "../route";
import { AgentBadge, Time } from "../ui/bits";
import { Loaded } from "../ui/Loaded";
import { Empty, Page } from "../ui/Shell";
import type { Agent, Conversation, OpenAsk, Post } from "../wire";
import { agentId, agentLine, conversationName, fullTime, personName } from "../words";
import { PostComposer } from "./Conversation";

/** Everything that does not go on without the person, in every place. */
export function WaitingView() {
  const waiting = useQuery(queries.waiting());
  const places = useQuery(queries.places());
  const labelOf = (key: string) =>
    places.data?.places.find((place) => place.key === key)?.label ?? key;

  return (
    <Page title="Waiting on you">
      <Loaded answer={waiting}>
        {({ asks, agents }) => (
          <div class="waiting">
            {asks.length + agents.length === 0 && (
              <Empty title="Nothing waits for you">
                <p>Questions from agents, and agents that cannot go on, show up here.</p>
              </Empty>
            )}
            {byConversation(asks).map(({ conversation, posts }) => (
              <AskCard
                key={conversation.id}
                conversation={conversation}
                posts={posts}
                place={labelOf(conversation.place)}
              />
            ))}
            {agents.map((agent) => (
              <AgentCard key={agentId(agent.person)} agent={agent} place={labelOf(agent.place)} />
            ))}
          </div>
        )}
      </Loaded>
    </Page>
  );
}

/** One answer goes to every open ask in its conversation, so they stand together over one composer. */
function byConversation(asks: readonly OpenAsk[]) {
  const found = new Map<number, { conversation: Conversation; posts: Post[] }>();
  for (const { conversation, post } of asks) {
    const known = found.get(conversation.id);
    if (known) known.posts.push(post);
    else found.set(conversation.id, { conversation, posts: [post] });
  }
  return [...found.values()];
}

function AskCard({
  conversation,
  posts,
  place,
}: {
  conversation: Conversation;
  posts: Post[];
  place: string;
}) {
  const { id, kind } = conversation;
  const name = conversationName(conversation);
  return (
    <section class="waiting-card" aria-label={`Asked in ${name}`}>
      <p class="quiet">
        <a href={hrefTo({ view: "channels", conversation: id })}>{name}</a> in {place}
      </p>
      {posts.map((post) => (
        <div key={post.id}>
          <p class="post-head">
            <strong>{personName(post.author)}</strong> asks{" "}
            <Time at={post.at}>{fullTime(post.at)}</Time>
          </p>
          <Markdown text={post.text} place={conversation.place} />
        </div>
      ))}
      <PostComposer
        id={id}
        label={kind === "direct" ? `Answer ${name}` : `Answer in ${name}`}
        mentions={kind === "direct" ? undefined : { place: conversation.place, where: kind }}
        onPosted={() => cache.again(queries.waiting().path)}
      />
    </section>
  );
}

function AgentCard({ agent, place }: { agent: Agent; place: string }) {
  const name = personName(agent.person);
  const line = agentLine(agent);
  return (
    <section class="waiting-card" aria-label={`${name} waits`}>
      <p class="ticket-state">
        <a href={hrefTo({ view: "agents", agent: agentId(agent.person) })}>
          <strong>{name}</strong>
        </a>
        <AgentBadge agent={agent} />
        <span class="quiet">
          {place}
          {agent.since !== null && (
            <>
              {" · since "}
              <Time at={agent.since}>{fullTime(agent.since)}</Time>
            </>
          )}
        </span>
      </p>
      {line && <p class="session-line">{line}</p>}
      {agent.holds.map(({ number, title }) => (
        <p key={number}>
          Holds{" "}
          <a href={hrefTo({ view: "ticket", place: agent.place, number })}>
            #{number} {title}
          </a>
        </p>
      ))}
    </section>
  );
}
