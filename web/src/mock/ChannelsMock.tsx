import { queries, useQuery } from "../data";
import { go, hrefTo, type OpenTicket, parseRoute } from "../route";
import { useEscape } from "../ui/escape";
import { Split } from "../ui/Shell";
import { useTitle } from "../ui/title";
import { OpenConversation, Sidebar } from "../views/Channels";
import { TicketBeside } from "../views/Ticket";
import type { AgentId } from "../wire";
import { AgentsDock, AgentsToggle, isPhone, usePanel } from "./AgentsDock";
import { ChannelMore } from "./Archive";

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
  const [open, setOpen] = usePanel("channels");
  const all = useQuery(queries.conversations(true)).data?.conversations ?? [];
  const worksiteOf = (id: number | null) => all.find((one) => one.id === id)?.worksite;
  const worksite = worksiteOf(conversation);
  const channel = hrefTo({ view: "channels", conversation });
  const under = agent ? hrefTo({ view: "channels", conversation, agent }) : channel;
  useEscape(ticket ? under : agent && channel);

  const panel = worksite !== undefined && (open || agent !== null);
  const shown = panel && !ticket;
  const toggle = () => {
    setOpen(!shown);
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
      // The Foreman of another worksite, in the list of channels, is not one of the agents here.
      const group = link.closest(".split-list .worksite-group");
      if (group && !group.querySelector("[aria-current]")) return;
      event.preventDefault();
      setOpen(true);
      go({ view: "channels", conversation, agent: route.agent });
    } else if (link.closest(".split-list") && route.view === "channels" && agent && !isPhone()) {
      // The panel is about the open worksite, so its agent goes when that changes.
      if (worksiteOf(route.conversation) !== worksite) return;
      event.preventDefault();
      go({ ...route, agent });
    }
  };

  const parts = ["channels-split", (ticket || panel) && "open", panel && "with-agents"];
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: it only changes where the links inside lead
    // biome-ignore lint/a11y/useKeyWithClickEvents: a key on a link is a click
    <div class={parts.filter(Boolean).join(" ")} onClick={beside}>
      <Split
        name="Conversations"
        list={<Sidebar open={conversation} more={(channel) => <ChannelMore channel={channel} />} />}
      >
        {conversation && (
          <OpenConversation
            key={conversation}
            id={conversation}
            archives={false}
            tools={
              worksite !== undefined && (
                <AgentsToggle worksite={worksite} on={shown} onToggle={toggle} />
              )
            }
          />
        )}
      </Split>
      {ticket && <TicketBeside ticket={ticket} back={under} />}
      {shown && <AgentsDock worksite={worksite} agent={agent} back={channel} onClose={toggle} />}
    </div>
  );
}
