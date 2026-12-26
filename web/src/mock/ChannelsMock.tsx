import { useState } from "preact/hooks";
import { queries, useQuery } from "../data";
import { go, hrefTo, type OpenTicket, parseRoute } from "../route";
import { Unread } from "../ui/bits";
import { useEscape } from "../ui/escape";
import { AgentsIcon } from "../ui/icons";
import { Split } from "../ui/Shell";
import { useTitle } from "../ui/title";
import { Fleet } from "../views/Agents";
import { OpenConversation, Sidebar } from "../views/Channels";
import { SessionPage } from "../views/Session";
import { TicketBeside } from "../views/Ticket";
import type { AgentId } from "../wire";
import { isStuck } from "../words";
import { ArchiveSwitch, ChannelMore, useArchivePlace } from "./Archive";
import "./dock.css";

const KEY = "hopper:agents-panel";
const isPhone = () => matchMedia("(max-width: 47.99rem)").matches;

/** A phone starts at the channel: there the panel covers it, so to remember it would hide what was asked for. */
function readOpen(): boolean {
  try {
    return !isPhone() && localStorage.getItem(KEY) !== null;
  } catch {
    return false;
  }
}

/** Channels with one place on the right, where the agents, the session of one and a ticket take turns. */
export function ChannelsMock({
  conversation,
  ticket = null,
  agent = null,
}: {
  conversation: number | null;
  ticket?: OpenTicket | null;
  agent?: AgentId | null;
}) {
  useTitle(conversation ? null : "Channels");
  const [open, setOpen] = useState(readOpen);
  const [place, setPlace] = useArchivePlace();
  const remember = (next: boolean) => {
    setOpen(next);
    try {
      if (next) localStorage.setItem(KEY, "1");
      else localStorage.removeItem(KEY);
    } catch {
      // It stays as it is on this page.
    }
  };
  const channel = hrefTo({ view: "channels", conversation });
  const under = agent ? hrefTo({ view: "channels", conversation, agent }) : channel;
  useEscape(ticket ? under : agent && channel);

  const panel = conversation !== null && (open || agent !== null);
  const shown = panel && !ticket;
  const toggle = () => {
    remember(!shown);
    location.hash = shown ? channel : under;
  };

  /** Links to a ticket and to an agent open on the right. The channel stays, or another one comes beside them. */
  const beside = (event: MouseEvent) => {
    if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey) return;
    const link = event.target instanceof Element && event.target.closest("a");
    if (!link || link.origin !== location.origin || link.dataset.leaves) return;
    const route = parseRoute(link.hash);
    const held = agent ? { agent } : {};
    if (route.view === "ticket" && conversation) {
      event.preventDefault();
      const { worksite, number } = route;
      go({ view: "channels", conversation, ticket: { worksite, number }, ...held });
    } else if (route.view === "agents" && route.agent && conversation) {
      event.preventDefault();
      remember(true);
      go({ view: "channels", conversation, agent: route.agent });
    } else if (link.closest(".split-list") && route.view === "channels" && agent && !isPhone()) {
      event.preventDefault();
      go({ ...route, agent });
    }
  };

  const close = (
    <button type="button" class="page-close" aria-label="Close the agents" onClick={toggle}>
      ×
    </button>
  );
  const parts = ["channels-split", (ticket || panel) && "open", panel && "with-agents"];
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: it only changes where the links inside lead
    // biome-ignore lint/a11y/useKeyWithClickEvents: a key on a link is a click
    <div class={parts.filter(Boolean).join(" ")} onClick={beside}>
      <Split
        name="Conversations"
        list={
          <Sidebar
            open={conversation}
            more={place === "list" ? (channel) => <ChannelMore channel={channel} /> : undefined}
            foot={<ArchiveSwitch place={place} onChange={setPlace} />}
          />
        }
      >
        {conversation && (
          <OpenConversation
            key={conversation}
            id={conversation}
            archives={place === "bar"}
            tools={<AgentsToggle on={shown} onToggle={toggle} />}
          />
        )}
      </Split>
      {ticket && <TicketBeside ticket={ticket} back={under} />}
      {shown && agent && (
        <div class="beside">
          <SessionPage
            key={agent}
            id={agent}
            back={channel}
            tools={
              <>
                <a
                  class="page-close"
                  href={hrefTo({ view: "agents", agent })}
                  data-leaves="yes"
                  aria-label="Open on a page of its own"
                  title="Open on a page of its own"
                >
                  ↗
                </a>
                {close}
              </>
            }
          />
        </div>
      )}
      {shown && !agent && (
        <section class="beside dock-list" aria-label="Agents">
          <header class="page-head">
            <h1>Agents</h1>
            <div class="page-tools">{close}</div>
          </header>
          <div class="page-body">
            <Fleet open={null} />
          </div>
        </section>
      )}
    </div>
  );
}

function AgentsToggle({ on, onToggle }: { on: boolean; onToggle: () => void }) {
  const agents = useQuery(queries.agents({ worksite: null })).data?.agents ?? [];
  return (
    <button
      type="button"
      class="button agents-toggle"
      aria-label="Agents"
      aria-pressed={on}
      onClick={onToggle}
    >
      <AgentsIcon />
      <span>Agents</span>
      <Unread count={agents.filter(isStuck).length} what="waiting for you" />
    </button>
  );
}
