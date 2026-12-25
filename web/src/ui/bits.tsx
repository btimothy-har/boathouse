import type { ComponentChildren } from "preact";
import { hrefTo } from "../route";
import type {
  Agent,
  ChildCount,
  Person,
  PlaceKey,
  TicketLabel,
  TicketRef,
  TicketState,
} from "../wire";
import { agentStates, fullTime, personName, stateNames } from "../words";

export const StateBadge = ({ state }: { state: TicketState }) => (
  <span class={`state state-${state}`}>{stateNames[state]}</span>
);

export const AgentBadge = ({ agent }: { agent: Agent }) => (
  <span class={`state agent-${agent.state}`}>{agentStates[agent.state]}</span>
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

/** What there is to read. It has another colour, and is there without a number too, on what waits for the person. */
export function Unread({
  count,
  what = "unread",
  needsYou = false,
}: {
  count: number;
  what?: string;
  needsYou?: boolean;
}) {
  if (count === 0 && !needsYou) return null;
  const looks = ["unread", needsYou && "needs-you", count === 0 && "dot"];
  return (
    <span class={looks.filter(Boolean).join(" ")} title={needsYou ? "Needs you" : undefined}>
      {count > 99 ? "99+" : count || null}
      <span class="hidden">
        {count > 0 && ` ${what}`}
        {needsYou && " needs you"}
      </span>
    </span>
  );
}

export const Time = ({ at, children }: { at: number; children: string }) => (
  <time dateTime={new Date(at).toISOString()} title={fullTime(at)}>
    {children}
  </time>
);

const HUES = 6;

/** The first letter of a name, in a colour that stays with it. The name itself stands beside it. */
export function Avatar({ person, small = false }: { person: Person; small?: boolean }) {
  const name = personName(person);
  const sum = [...name].reduce((all, letter) => all + letter.charCodeAt(0), 0);
  const hue = person.kind === "operator" ? `hue-${sum % HUES}` : `avatar-${person.kind}`;
  return (
    <span class={small ? `avatar small ${hue}` : `avatar ${hue}`} aria-hidden="true">
      {name.charAt(0).toUpperCase()}
    </span>
  );
}
