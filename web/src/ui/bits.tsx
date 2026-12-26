import type { ComponentChildren } from "preact";
import { hrefTo } from "../route";
import type {
  Agent,
  ChildCount,
  Person,
  TicketLabel,
  TicketRef,
  TicketState,
  WorksiteKey,
} from "../wire";
import { agentStates, fullTime, personName, stateNames } from "../words";

export const StateBadge = ({ state }: { state: TicketState }) => (
  <span class={`state state-${state}`}>{stateNames[state]}</span>
);

export const AgentBadge = ({ agent }: { agent: Agent }) => (
  <span class={`state agent-${agent.state}`}>{agentStates[agent.state]}</span>
);

export const TicketLink = ({
  worksite,
  ticket: { number, title },
}: {
  worksite: WorksiteKey;
  ticket: Pick<TicketRef, "number" | "title">;
}) => (
  <a href={hrefTo({ view: "ticket", worksite, number })}>
    #{number} {title}
  </a>
);

/** How many of the tickets under one are closed. */
export const Progress = ({ all, closed }: ChildCount) => (
  <span class="progress">
    <progress max={all} value={closed} aria-hidden="true" />
    {closed} of {all} closed
  </span>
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

/** How much there is to read or to look at. */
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

/** The class of one of the six colours that things are told apart by. */
export const hue = (number: number) => `hue-${number % 6}`;

/** The first letter of a name, in a colour that stays with it. The name itself stands beside it. */
export function Avatar({ person, small = false }: { person: Person; small?: boolean }) {
  const name = personName(person);
  const sum = [...name].reduce((all, letter) => all + letter.charCodeAt(0), 0);
  const colour = person.kind === "operator" ? hue(sum) : `avatar-${person.kind}`;
  return (
    <span class={small ? `avatar small ${colour}` : `avatar ${colour}`} aria-hidden="true">
      {name.charAt(0).toUpperCase()}
    </span>
  );
}
