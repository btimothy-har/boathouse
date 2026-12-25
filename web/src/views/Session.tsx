import { useState } from "preact/hooks";
import { agentMoved, api, mayBeLost, queries, useQuery } from "../data";
import { hrefTo } from "../route";
import { AgentBadge, Fact, PlanBadge, StateBadge, TicketLink, Time } from "../ui/bits";
import { ActionButton, FormDialog } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import { Page } from "../ui/Shell";
import type { Agent, AgentId } from "../wire";
import {
  type AgentOffer,
  agentLine,
  agentOffers,
  fullTime,
  personName,
  terminalCommand,
} from "../words";
import { Scratchpad } from "./Scratchpad";
import { Terminal } from "./Terminal";
import { Transcript } from "./Transcript";

const LIST = hrefTo({ view: "agents", agent: null });

export function SessionPage({ id }: { id: AgentId }) {
  const answer = useQuery(queries.agent(id));
  const agent = answer.data;
  const name = agent ? personName(agent.person) : "Agent";
  const [tab, setTab] = useState<Tab>("Session");
  // Only a Dockmaster keeps notes.
  const tabs: Tab[] =
    agent?.person.kind === "dockmaster"
      ? ["Session", "Terminal", "Notes"]
      : ["Session", "Terminal"];

  return (
    <Page
      title={name}
      back={LIST}
      scrolls={false}
      tools={
        <div class="tabs">
          {tabs.map((one) => (
            <button key={one} type="button" aria-pressed={one === tab} onClick={() => setTab(one)}>
              {one}
            </button>
          ))}
        </div>
      }
    >
      <div class="session">
        <Loaded answer={answer}>{(held) => <About id={id} agent={held} />}</Loaded>
        {agent && tab === "Session" && <Transcript id={id} agent={agent} />}
        {agent && tab === "Terminal" && <Terminal id={id} />}
        {agent && tab === "Notes" && <Scratchpad id={id} place={agent.place} />}
      </div>
    </Page>
  );
}

type Tab = "Session" | "Terminal" | "Notes";

function About({ id, agent }: { id: AgentId; agent: Agent }) {
  const [asking, setAsking] = useState<"restart" | "close" | null>(null);
  const line = agentLine(agent);
  // It is no trouble of this page when there are none to show.
  const [plan, ...earlier] = useQuery(queries.plansOf(id, agent.place)).data?.plans ?? [];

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
      {agent.state !== "closed" && (
        <p class="session-line">
          <span class="quiet">Talk to it in a terminal:</span> <code>{terminalCommand(agent)}</code>
        </p>
      )}
      <div class="buttons">
        {agentOffers(agent).map((offer) =>
          offer === "stop" ? (
            // Another state is another button: what went wrong with a stop does not outlast the turn.
            <ActionButton
              key={`stop ${agent.state} ${agent.since}`}
              name="Stop"
              action={() => api.stopAgent(id)}
            />
          ) : (
            <button key={offer} type="button" class="button" onClick={() => setAsking(offer)}>
              {OFFER_NAMES[offer]}
            </button>
          ),
        )}
        {plan && (
          <a class="button" href={hrefTo({ view: "plan", plan: plan.id })}>
            Float plan <PlanBadge plan={plan} />
          </a>
        )}
      </div>
      {(agent.holds.length > 0 || agent.copy || earlier.length > 0) && (
        <details class="ticket-more">
          <summary>Tickets and working copy</summary>
          <dl>
            {agent.holds.length > 0 && (
              <Fact name="Holds">
                {agent.holds.map((ticket) => (
                  <p key={ticket.number}>
                    <TicketLink place={agent.place} ticket={ticket} />{" "}
                    <StateBadge state={ticket.state} />
                  </p>
                ))}
              </Fact>
            )}
            {earlier.length > 0 && (
              <Fact name="Earlier plans">
                {earlier.map((one) => (
                  <p key={one.id}>
                    <a href={hrefTo({ view: "plan", plan: one.id })}>
                      {one.goals[0] ?? `Plan ${one.id}`}
                    </a>{" "}
                    <PlanBadge plan={one} />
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
          await mayBeLost(
            offer === "restart" ? api.restartAgent(id) : api.closeAgent(id),
            "Look at its state",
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
