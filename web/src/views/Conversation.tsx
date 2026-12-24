import type { ComponentChildren, RefObject } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { api, cache, queries, useQuery } from "../data";
import { Markdown } from "../markdown";
import { type Line, lines, type Timeline, withNewest, withOlder } from "../timeline";
import { Time } from "../ui/bits";
import { Composer } from "../ui/Composer";
import { Failure, useSending } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import type { PlaceKey, PostsResponse } from "../wire";
import { changeWords, clock, dayName, personName } from "../words";

/** Whether an element is on the screen of a page that is being looked at. */
function useSeen(target: RefObject<Element | null>): boolean {
  const [seen, setSeen] = useState(false);
  useEffect(() => {
    if (!target.current) return;
    let within = false;
    const update = () => setSeen(within && document.visibilityState === "visible");
    const observer = new IntersectionObserver((entries) => {
      within = entries.at(-1)?.isIntersecting ?? false;
      update();
    });
    observer.observe(target.current);
    document.addEventListener("visibilitychange", update);
    return () => {
      observer.disconnect();
      document.removeEventListener("visibilitychange", update);
    };
  }, [target]);
  return seen;
}

/** Everything said in one conversation, oldest first. What reaches the screen is marked as read. */
export function Posts({ id }: { id: number }) {
  const answer = useQuery(queries.posts(id));
  return <Loaded answer={answer}>{(page) => <PostList key={id} page={page} />}</Loaded>;
}

function PostList({ page }: { page: PostsResponse }) {
  const { conversation } = page;
  const [held, setHeld] = useState<Timeline>(() => withNewest(null, page));
  // Where the person had read to when this was opened. The line stays there while they read on.
  const [readThrough] = useState(conversation.read_through);
  const end = useRef<HTMLDivElement>(null);
  const atEnd = useSeen(end);
  const marked = useRef(0);

  useLayoutEffect(() => setHeld((before) => withNewest(before, page)), [page]);

  const newest = held.posts.at(-1)?.id ?? 0;
  const { id, unread } = conversation;
  useEffect(() => {
    if (!atEnd || unread === 0 || marked.current >= newest) return;
    marked.current = newest;
    api.markRead(id, newest).catch(() => {
      // Nothing is lost: it stays unread, and the next post or visit tries again.
      marked.current = 0;
    });
  }, [atEnd, unread, newest, id]);

  const older = useSending(async () => {
    const before = held.posts[0]?.id;
    if (!before) return;
    const more = await api.olderPosts(id, before);
    setHeld((now) => withOlder(now, before, more));
  });

  return (
    <div class="posts">
      {held.older && (
        <div class="older">
          <button
            type="button"
            class="button"
            disabled={older.sending}
            onClick={() => void older.send()}
          >
            Show older posts
          </button>
          <Failure message={older.failure} />
        </div>
      )}
      {held.posts.length === 0 && <p class="quiet">Nobody has said anything here yet.</p>}
      <ol class="post-list" aria-label="Posts">
        {lines(held.posts, readThrough).map((line) => (
          <PostLine key={line.post.id} line={line} place={conversation.place} />
        ))}
      </ol>
      <div ref={end} class="posts-end" />
    </div>
  );
}

function PostLine({ line, place }: { line: Line; place: PlaceKey }) {
  const { post, startsDay, startsNew, joins } = line;
  const name = personName(post.author);
  return (
    <li class={joins ? "post joins" : "post"}>
      {startsDay && <p class="divider">{dayName(post.at, Date.now())}</p>}
      {startsNew && <p class="divider new">New</p>}
      {post.change ? (
        <p class="change">
          <strong>{name}</strong> {changeWords[post.change]} ·{" "}
          <Time at={post.at}>{clock(post.at)}</Time>
        </p>
      ) : (
        <p class={joins ? "post-head hidden" : "post-head"}>
          <strong class={`person person-${post.author.kind}`}>{name}</strong>{" "}
          <Time at={post.at}>{clock(post.at)}</Time>
        </p>
      )}
      {post.text && <Markdown text={post.text} place={place} />}
    </li>
  );
}

/** Where a post is written. `onPosted` runs once it is stored. */
export function PostComposer({
  id,
  label,
  onPosted,
}: {
  id: number;
  label: string;
  onPosted?: () => void;
}) {
  return (
    <Composer
      draft={`conversation:${id}`}
      label={label}
      onSend={async (text, key) => {
        await api.writePost(id, { text, key });
        // The feed says so too, but it may be down.
        cache.again(queries.posts(id).path);
        onPosted?.();
      }}
    />
  );
}

/** A scroller that opens at its end and stays there while more is added. */
export function FromTheEnd({ children }: { children: ComponentChildren }) {
  return (
    <div class="from-the-end">
      <div>{children}</div>
    </div>
  );
}
