import type { Agent, TicketLabel, TicketState } from "../wire";
import { agentState, fullTime, stateNames, stoppedWithWork } from "../words";

export const StateBadge = ({ state }: { state: TicketState }) => (
  <span class={`state state-${state}`}>{stateNames[state]}</span>
);

export const AgentBadge = ({ agent }: { agent: Agent }) => (
  <span class={`state agent-${stoppedWithWork(agent) ? "stopped" : agent.state}`}>
    {agentState(agent)}
  </span>
);

export const Labels = ({ labels }: { labels: readonly TicketLabel[] }) => (
  <>
    {labels.map(({ name, colour }) => (
      <span key={name} class={`label label-${colour}`}>
        {name}
      </span>
    ))}
  </>
);

export function Unread({ count }: { count: number }) {
  if (count === 0) return null;
  return (
    <span class="unread">
      {count > 99 ? "99+" : count}
      <span class="hidden"> unread</span>
    </span>
  );
}

export const Time = ({ at, children }: { at: number; children: string }) => (
  <time dateTime={new Date(at).toISOString()} title={fullTime(at)}>
    {children}
  </time>
);
