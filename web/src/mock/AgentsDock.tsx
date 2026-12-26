import { useState } from "preact/hooks";
import { queries, useQuery } from "../data";
import { hrefTo } from "../route";
import { Unread } from "../ui/bits";
import { Toggle } from "../ui/Dialog";
import { AgentsIcon } from "../ui/icons";
import { Loaded } from "../ui/Loaded";
import { WorksiteAgents } from "../views/Agents";
import { SessionPage } from "../views/Session";
import type { AgentId, WorksiteKey } from "../wire";
import { isStuck } from "../words";
import "./dock.css";

export const isPhone = () => matchMedia("(max-width: 47.99rem)").matches;

/**
 * Whether the panel of a page is open. The browser remembers it for Channels and for the Board, each by itself. A
 * phone starts without it: there the panel covers the page, so to remember it would hide what was asked for.
 */
export function usePanel(page: "channels" | "board"): [boolean, (open: boolean) => void] {
  const key = `hopper:agents-panel:${page}`;
  const [open, setOpen] = useState(() => {
    try {
      return !isPhone() && localStorage.getItem(key) !== null;
    } catch {
      return false;
    }
  });
  return [
    open,
    (next) => {
      setOpen(next);
      try {
        if (next) localStorage.setItem(key, "1");
        else localStorage.removeItem(key);
      } catch {
        // It stays as it is on this page.
      }
    },
  ];
}

/** Opens the panel, and says how many agents of the worksite are stuck. Without a worksite it is about all of them. */
export function AgentsToggle({
  worksite,
  on,
  onToggle,
}: {
  worksite: WorksiteKey | null;
  on: boolean;
  onToggle: () => void;
}) {
  const agents = useQuery(queries.agents({ worksite })).data?.agents ?? [];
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

/** The agents of the open worksite, or the session of one of them. */
export function AgentsDock({
  worksite,
  agent,
  back,
  onClose,
}: {
  /** Null on a board of every worksite, which has the agents of all. */
  worksite: WorksiteKey | null;
  agent: AgentId | null;
  /** The address of the page with the list. */
  back: string;
  onClose: () => void;
}) {
  const close = (
    <button type="button" class="page-close" aria-label="Close the agents" onClick={onClose}>
      ×
    </button>
  );
  if (!agent) {
    return (
      <section class="beside dock-list" aria-label="Agents">
        <header class="page-head">
          <h1>Agents</h1>
          <div class="page-tools">{close}</div>
        </header>
        <div class="page-body">
          <Agents key={worksite} worksite={worksite} />
        </div>
      </section>
    );
  }
  return (
    <div class="beside">
      <SessionPage
        key={agent}
        id={agent}
        back={back}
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
  );
}

function Agents({ worksite }: { worksite: WorksiteKey | null }) {
  const [closed, setClosed] = useState(false);
  const agents = useQuery(queries.agents({ worksite, closed }));
  const worksites = useQuery(queries.worksites()).data?.worksites ?? [];
  return (
    <div class="sidebar">
      <Loaded answer={agents}>
        {(held) => (
          <>
            {worksites
              .filter(({ key }) => worksite === null || key === worksite)
              .map((one) => (
                <WorksiteAgents
                  key={one.key}
                  worksite={one}
                  open={null}
                  agents={held.agents.filter((agent) => agent.worksite === one.key)}
                />
              ))}
          </>
        )}
      </Loaded>
      <div class="sidebar-foot">
        <Toggle on={closed} onChange={setClosed}>
          Show closed agents
        </Toggle>
      </div>
    </div>
  );
}
