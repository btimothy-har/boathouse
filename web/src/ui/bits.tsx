import type { ComponentChildren } from "preact";
import { hrefTo } from "../route";
import type { Agent, PlaceKey, Plan, TicketLabel, TicketRef, TicketState } from "../wire";
import { agentState, fullTime, planStages, stateNames, stoppedWithWork } from "../words";

export const StateBadge = ({ state }: { state: TicketState }) => (
  <span class={`state state-${state}`}>{stateNames[state]}</span>
);

export const AgentBadge = ({ agent }: { agent: Agent }) => (
  <span class={`state agent-${stoppedWithWork(agent) ? "stopped" : agent.state}`}>
    {agentState(agent)}
  </span>
);

export const PlanBadge = ({ plan }: { plan: Plan }) => (
  <span class={`state plan-${plan.stage}`}>{planStages[plan.stage]}</span>
);

export const TicketLink = ({
  place,
  ticket: { number, title },
}: {
  place: PlaceKey;
  ticket: Pick<TicketRef, "number" | "title">;
}) => (
  <a href={hrefTo({ view: "ticket", place, number })}>
    #{number} {title}
  </a>
);

/** One line of a `dl`. */
export const Fact = ({ name, children }: { name: string; children: ComponentChildren }) => (
  <div>
    <dt>{name}</dt>
    <dd>{children}</dd>
  </div>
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

export function Unread({ count, what = "unread" }: { count: number; what?: string }) {
  if (count === 0) return null;
  return (
    <span class="unread">
      {count > 99 ? "99+" : count}
      <span class="hidden"> {what}</span>
    </span>
  );
}

export const Time = ({ at, children }: { at: number; children: string }) => (
  <time dateTime={new Date(at).toISOString()} title={fullTime(at)}>
    {children}
  </time>
);
