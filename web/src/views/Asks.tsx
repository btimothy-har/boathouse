import { cache, queries, useQuery } from "../data";
import { Markdown } from "../markdown";
import { askedBy } from "../needs";
import { TicketLink, Time } from "../ui/bits";
import type { AgentId } from "../wire";
import { fullTime } from "../words";
import { PostComposer } from "./Conversation";

/** What an agent asked the person outside the channels. One answer is for all it asked in one conversation. */
export function Asks({ agent, name }: { agent: AgentId; name: string }) {
  const asked = askedBy(agent, useQuery(queries.waiting()).data);
  return (
    <>
      {asked.map((asks) => {
        const conversation = asks[0]?.conversation;
        if (!conversation) return null;
        const { id, place } = conversation;
        return (
          <section key={id} class="asks" aria-label={`${name} asks`}>
            {asks.map(({ post }) => (
              <div key={post.id}>
                <p class="post-head">
                  <strong>{name}</strong> asks <Time at={post.at}>{fullTime(post.at)}</Time>
                </p>
                {conversation.kind === "ticket" && (
                  <p class="quiet">
                    About <TicketLink place={place} ticket={conversation} />
                  </p>
                )}
                <Markdown text={post.text} place={place} />
              </div>
            ))}
            <PostComposer
              id={id}
              label={`Answer ${name}`}
              onPosted={() => cache.again(queries.waiting().path)}
            />
          </section>
        );
      })}
    </>
  );
}
