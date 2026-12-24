import type { ComponentChildren } from "preact";
import { useCallback, useEffect, useMemo, useState } from "preact/hooks";
import { agentMoved, api, isUnreachable, queries, useQuery } from "../data";
import { Markdown } from "../markdown";
import { hrefTo } from "../route";
import { type Item, itemsOf, withMore } from "../transcript";
import { AgentBadge, StateBadge, Time } from "../ui/bits";
import { Failure, FormDialog, useSending } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import { Page } from "../ui/Shell";
import type { Agent, AgentId, TerminalKey, TranscriptEntry } from "../wire";
import { type AgentOffer, agentLine, agentOffers, clock, fullTime, personName } from "../words";
import { FromTheEnd, PostComposer } from "./Conversation";

const LIST = hrefTo({ view: "agents", agent: null });
const POLL = 1500;
const SHOWN = 200;

export function SessionPage({ id }: { id: AgentId }) {
  const answer = useQuery(queries.agent(id));
  const agent = answer.data;
  const name = agent ? personName(agent.person) : "Agent";
  const [terminal, setTerminal] = useState(false);

  useEffect(() => {
    document.title = `${name} · Boathouse`;
  }, [name]);

  return (
    <Page
      title={name}
      back={LIST}
      scrolls={false}
      tools={
        <div class="tabs">
          <button type="button" aria-pressed={!terminal} onClick={() => setTerminal(false)}>
            Session
          </button>
          <button type="button" aria-pressed={terminal} onClick={() => setTerminal(true)}>
            Terminal
          </button>
        </div>
      }
      foot={
        agent &&
        agent.state !== "closed" && (
          <PostComposer id={agent.conversation_id} label={`Write to ${name}`} />
        )
      }
    >
      <div class="session">
        <Loaded answer={answer}>{(held) => <About id={id} agent={held} />}</Loaded>
        {agent && (terminal ? <Terminal id={id} /> : <Transcript id={id} agent={agent} />)}
      </div>
    </Page>
  );
}

const Fact = ({ name, children }: { name: string; children: ComponentChildren }) => (
  <div>
    <dt>{name}</dt>
    <dd>{children}</dd>
  </div>
);

function About({ id, agent }: { id: AgentId; agent: Agent }) {
  const [asking, setAsking] = useState<"restart" | "close" | null>(null);
  const line = agentLine(agent);

  return (
    <section class="session-about" aria-label="About this agent">
      <p class="ticket-state">
        <AgentBadge agent={agent} />
        {agent.since !== null && (
          <span class="quiet">
            since <Time at={agent.since}>{fullTime(agent.since)}</Time>
          </span>
        )}
      </p>
      {line && <p class="session-line">{line}</p>}
      <div class="buttons">
        {agentOffers(agent).map((offer) =>
          offer === "stop" ? (
            // Another state is another button: what went wrong with a stop does not outlast the turn.
            <StopButton key={`stop ${agent.state} ${agent.since}`} id={id} />
          ) : (
            <button key={offer} type="button" class="button" onClick={() => setAsking(offer)}>
              {OFFER_NAMES[offer]}
            </button>
          ),
        )}
        <a class="button" href={hrefTo({ view: "channels", conversation: agent.conversation_id })}>
          Direct line
        </a>
      </div>
      {(agent.holds.length > 0 || agent.copy) && (
        <details class="ticket-more">
          <summary>Tickets and working copy</summary>
          <dl>
            {agent.holds.length > 0 && (
              <Fact name="Holds">
                {agent.holds.map((ticket) => (
                  <p key={ticket.number}>
                    <a href={hrefTo({ view: "ticket", place: agent.place, number: ticket.number })}>
                      #{ticket.number} {ticket.title}
                    </a>{" "}
                    <StateBadge state={ticket.state} />
                  </p>
                ))}
              </Fact>
            )}
            {agent.copy && (
              <>
                <Fact name="Branch">
                  <code>{agent.copy.branch}</code>
                </Fact>
                <Fact name="Working copy">
                  <code>{agent.copy.path}</code>
                </Fact>
              </>
            )}
          </dl>
        </details>
      )}
      {asking && (
        <SureDialog id={id} agent={agent} offer={asking} onClose={() => setAsking(null)} />
      )}
    </section>
  );
}

function StopButton({ id }: { id: AgentId }) {
  const stopping = useSending(() => api.stopAgent(id));
  return (
    <>
      <button
        type="button"
        class="button"
        disabled={stopping.sending}
        onClick={() => void stopping.send()}
      >
        Stop
      </button>
      <Failure message={stopping.failure} />
    </>
  );
}

const OFFER_NAMES: Record<Exclude<AgentOffer, "stop">, string> = {
  restart: "Restart",
  close: "Close",
};

function SureDialog({
  id,
  agent,
  offer,
  onClose,
}: {
  id: AgentId;
  agent: Agent;
  offer: "restart" | "close";
  onClose: () => void;
}) {
  const boat = agent.person.kind === "skipper";
  return (
    <FormDialog
      title={`${OFFER_NAMES[offer]} ${personName(agent.person)}`}
      submit={OFFER_NAMES[offer]}
      onClose={onClose}
      onSubmit={async () => {
        try {
          await (offer === "restart" ? api.restartAgent(id) : api.closeAgent(id));
        } catch (error) {
          if (!isUnreachable(error)) throw error;
          throw new Error(
            "The answer got lost, so this may have happened or not. Look at its state before you try again.",
          );
        } finally {
          agentMoved(agent.place, id);
        }
      }}
    >
      {offer === "restart" && (
        <p>
          It goes on with the same conversation in a new session. A turn that runs now is cut off.
        </p>
      )}
      {offer === "close" && boat && (
        <p>
          Its session ends, its tickets go back to the queue and its working copy is removed. Work
          that was not committed is saved as a patch first, and the branch stays. This can take a
          while.
        </p>
      )}
      {offer === "close" && !boat && (
        <p>The dock ends with its Dockmaster. Its boats have to be closed first.</p>
      )}
    </FormDialog>
  );
}

/** Runs `read` over and over while the page is looked at. It answers with how long to wait until the next time. */
function usePolling(read: (stopped: () => boolean) => Promise<number>): string | null {
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    async function turn() {
      let wait = POLL;
      if (document.visibilityState === "visible") {
        try {
          wait = await read(() => stopped);
          if (!stopped) setFailure(null);
        } catch (error) {
          if (!stopped) setFailure(error instanceof Error ? error.message : "That did not work.");
        }
      }
      if (!stopped) timer = setTimeout(turn, wait);
    }
    void turn();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [read]);
  return failure;
}

function Transcript({ id, agent }: { id: AgentId; agent: Agent }) {
  const [entries, setEntries] = useState<readonly TranscriptEntry[] | null>(null);
  const [shown, setShown] = useState(SHOWN);
  const read = useMemo(() => {
    let next: string | null = null;
    let caughtUp = false;
    return async (stopped: () => boolean) => {
      const answer = await api.transcript(id, next);
      if (stopped()) return POLL;
      next = answer.next;
      setEntries((held) => withMore(held ?? [], answer));
      // Page after page up to the end, and calmly from then on, however much the agent writes.
      if (answer.fresh) caughtUp = false;
      if (answer.entries.length === 0) caughtUp = true;
      return caughtUp ? POLL : 0;
    };
  }, [id]);
  const failure = usePolling(read);
  const items = useMemo(() => itemsOf(entries ?? []), [entries]);
  const from = Math.max(0, items.length - shown);

  return (
    <div class="session-body">
      <Failure message={failure} />
      {entries === null && !failure && <p class="loading">Loading…</p>}
      <FromTheEnd>
        {from > 0 && (
          <div class="older">
            <button type="button" class="button" onClick={() => setShown(shown + SHOWN)}>
              Show earlier entries
            </button>
          </div>
        )}
        {entries !== null && items.length === 0 && (
          <p class="quiet session-empty">Nothing has happened in this session yet.</p>
        )}
        <ol class="transcript" aria-label="Session">
          {items.slice(from).map((item, index) => (
            // Entries are only ever added at the end, so a place in the list is a name.
            <li key={from + index} class={`entry entry-${item.kind}`}>
              <Entry item={item} agent={agent} />
            </li>
          ))}
        </ol>
      </FromTheEnd>
    </div>
  );
}

const At = ({ at }: { at: number | null }) =>
  at === null ? null : <Time at={at}>{clock(at)}</Time>;

function Entry({ item, agent }: { item: Item; agent: Agent }) {
  switch (item.kind) {
    case "told":
    case "said":
      return (
        <>
          <p class="post-head">
            <strong>{item.kind === "told" ? "Told" : personName(agent.person)}</strong>{" "}
            <At at={item.at} />
          </p>
          <Markdown text={item.text} place={agent.place} />
        </>
      );
    case "thought":
      return (
        <details>
          <summary>
            Thought <At at={item.at} />
          </summary>
          <Markdown text={item.text} place={agent.place} />
        </details>
      );
    case "shortened":
      return (
        <details>
          <summary>
            The conversation was shortened <At at={item.at} />
          </summary>
          <Markdown text={item.summary} place={agent.place} />
        </details>
      );
    case "called":
      return (
        <details>
          <summary>
            <code>{item.tool}</code>{" "}
            <span class={item.result?.failed ? "failure" : "quiet"}>
              {item.result ? (item.result.failed ? "failed" : "done") : "no answer yet"}
            </span>{" "}
            <At at={item.at} />
          </summary>
          <pre>{JSON.stringify(item.arguments, null, 2)}</pre>
          {item.result && <pre>{item.result.text}</pre>}
        </details>
      );
    case "returned":
      return (
        <details>
          <summary>
            An answer to an earlier call <At at={item.at} />
          </summary>
          <pre>{item.text}</pre>
        </details>
      );
    case "failed":
      return (
        <p class="failure">
          {item.text} <At at={item.at} />
        </p>
      );
  }
}

const KEYS: [TerminalKey, string, string][] = [
  ["enter", "Enter", "Enter"],
  ["escape", "Esc", "Escape"],
  ["up", "↑", "Up"],
  ["down", "↓", "Down"],
  ["left", "←", "Left"],
  ["right", "→", "Right"],
];

function Terminal({ id }: { id: AgentId }) {
  const [text, setText] = useState<string | null>(null);
  const read = useCallback(
    async (stopped: () => boolean) => {
      const screen = await api.screen(id);
      if (!stopped()) setText(screen.text);
      return POLL;
    },
    [id],
  );
  const failure = usePolling(read);
  const [refused, setRefused] = useState<string | null>(null);

  async function press(wanted: TerminalKey) {
    setRefused(null);
    try {
      await api.pressKey(id, { key: wanted });
      setText((await api.screen(id)).text);
    } catch (error) {
      setRefused(error instanceof Error ? error.message : "That key was not pressed.");
    }
  }

  return (
    <div class="session-body">
      <Failure message={failure} />
      {text === null && !failure && <p class="loading">Loading…</p>}
      {/* biome-ignore lint/a11y/noNoninteractiveTabindex: it scrolls, so a keyboard has to reach it */}
      <section class="screen" aria-label="Terminal screen" tabIndex={0}>
        <pre>{text}</pre>
      </section>
      <div class="buttons keys">
        {KEYS.map(([name, label, spoken]) => (
          <button
            key={name}
            type="button"
            class="button"
            aria-label={`Press ${spoken}`}
            onClick={() => void press(name)}
          >
            {label}
          </button>
        ))}
      </div>
      <Failure message={refused} />
    </div>
  );
}
