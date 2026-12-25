import type { Conversation, Post, PostsResponse } from "./wire";
import { sameDay, samePerson } from "./words";

/** The posts on the page: the newest ones, and every older one that was asked for, without a gap. */
export interface Timeline {
  posts: Post[];
  /** There are more before the first one. */
  older: boolean;
}

/** Takes in the newest page after it was read again. */
export function withNewest(held: Timeline | null, page: PostsResponse): Timeline {
  const [first] = page.posts;
  const last = held?.posts.at(-1);
  // When more was written than one page holds, joining the two would hide what lies between.
  const gap = page.older && first && last && first.id > last.id;
  if (!held || !first || gap) return { posts: page.posts, older: page.older };
  const before = held.posts.filter((post) => post.id < first.id);
  return {
    posts: [...before, ...page.posts],
    older: before.length > 0 ? held.older : page.older,
  };
}

/** Puts the page that was asked for with `before` in front, unless the timeline has started afresh since. */
export function withOlder(held: Timeline, before: number, page: PostsResponse): Timeline {
  if (held.posts[0]?.id !== before) return held;
  return { posts: [...page.posts, ...held.posts], older: page.older };
}

/** The person's posts among these that nobody has answered, by id. */
export function openPosts({ kind, unanswered }: Conversation, posts: readonly Post[]): Set<number> {
  // The server knows more than what is on the page.
  if (unanswered === 0) return new Set();
  // The answer to a question is for whoever asked. Without a receipt it was typed at that agent's terminal.
  const answers = new Set(posts.map(({ ask }) => (ask?.state === "answered" ? ask.by : null)));
  const isOpen = ({ id, author, change, receipts }: Post) => {
    if (author.kind !== "human" || change) return false;
    if (receipts.length === 0) return kind === "channel" && !answers.has(id);
    return receipts.every((one) => one.progress !== "answered");
  };
  return new Set(posts.filter(isOpen).map((post) => post.id));
}

export interface Line {
  post: Post;
  /** It is the first of its day. */
  startsDay: boolean;
  /** The first one that the person has not read. */
  startsNew: boolean;
  /** It follows a post by the same one closely, so the name is not shown again. */
  joins: boolean;
}

const CLOSE = 5 * 60_000;

export function lines(posts: readonly Post[], readThrough: number): Line[] {
  const firstNew = posts.find((post) => post.id > readThrough && post.author.kind !== "human");
  return posts.map((post, index) => {
    const before = posts[index - 1];
    const startsDay = !before || !sameDay(before.at, post.at);
    const startsNew = post === firstNew;
    const joins =
      !startsDay &&
      !startsNew &&
      !before.change &&
      !post.change &&
      samePerson(before.author, post.author) &&
      post.at - before.at < CLOSE;
    return { post, startsDay, startsNew, joins };
  });
}
