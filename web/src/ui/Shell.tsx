import type { ComponentChildren, ComponentType } from "preact";
import { BOARD, hrefTo, type Section } from "../route";
import { Unread } from "./bits";
import { AgentsIcon, BackIcon, BoardIcon, ChannelsIcon, SettingsIcon, WaitingIcon } from "./icons";
import { useTitle } from "./title";

const SECTIONS: [Section, string, string, ComponentType][] = [
  ["waiting", "Waiting", hrefTo({ view: "waiting" }), WaitingIcon],
  ["channels", "Channels", hrefTo({ view: "channels", conversation: null }), ChannelsIcon],
  ["board", "Board", hrefTo(BOARD), BoardIcon],
  ["agents", "Agents", hrefTo({ view: "agents", agent: null }), AgentsIcon],
  ["settings", "Settings", hrefTo({ view: "settings" }), SettingsIcon],
];

/** The sections, down the side on a wide screen and along the bottom on a phone, around the open one. */
export function Shell({
  section,
  unread = 0,
  waiting = 0,
  notice,
  children,
}: {
  section: Section | null;
  /** Posts in the channels and tickets that the person has not read. */
  unread?: number;
  /** What does not go on without the person. */
  waiting?: number;
  /** Something about the whole app that the person has to know. */
  notice?: string | null;
  children: ComponentChildren;
}) {
  return (
    <div class="shell">
      <nav class="sections" aria-label="Sections">
        {SECTIONS.map(([id, name, href, SectionIcon]) => (
          <a key={id} href={href} aria-current={id === section ? "page" : undefined}>
            <SectionIcon />
            <span>{name}</span>
            {id === "waiting" && <Unread count={waiting} what="waiting for you" />}
            {id === "channels" && <Unread count={unread} />}
          </a>
        ))}
      </nav>
      <main class="view">
        {notice && (
          <p class="notice" role="status">
            {notice}
          </p>
        )}
        <div class="view-body">{children}</div>
      </main>
    </div>
  );
}

/** A list beside what is open in it. A phone shows one of the two: the list, until something is open. */
export function Split({
  name,
  list,
  children,
}: {
  name: string;
  list: ComponentChildren;
  /** What is open, or nothing. */
  children?: ComponentChildren;
}) {
  return (
    <div class={children ? "split open" : "split"}>
      <section class="split-list" aria-label={name}>
        {list}
      </section>
      <div class="split-detail">{children ?? <Empty title="Nothing is open" />}</div>
    </div>
  );
}

/** One page: a heading that stays in place, what scrolls under it, and a foot such as a composer. */
export function Page({
  title,
  back,
  tools,
  scrolls = true,
  foot,
  children,
}: {
  title: string;
  /** Where the back button of a phone goes. */
  back?: string;
  /** Buttons beside the title. */
  tools?: ComponentChildren;
  /** Off when something inside scrolls by itself. */
  scrolls?: boolean;
  foot?: ComponentChildren;
  children: ComponentChildren;
}) {
  useTitle(title);
  return (
    <section class="page" aria-label={title}>
      <header class="page-head">
        {back && (
          <a class="page-back" href={back} aria-label="Back">
            <BackIcon />
          </a>
        )}
        <h1>{title}</h1>
        {tools && <div class="page-tools">{tools}</div>}
      </header>
      <div class={scrolls ? "page-body" : "page-body still"}>{children}</div>
      {foot && <footer class="page-foot">{foot}</footer>}
    </section>
  );
}

export function Empty({ title, children }: { title: string; children?: ComponentChildren }) {
  return (
    <div class="empty">
      <p class="empty-title">{title}</p>
      {children}
    </div>
  );
}
