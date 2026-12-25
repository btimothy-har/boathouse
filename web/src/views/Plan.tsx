import { useState } from "preact/hooks";
import { api, mayBeLost, planMoved, queries, useQuery } from "../data";
import { useDraft } from "../drafts";
import { Markdown } from "../markdown";
import { hrefTo } from "../route";
import { PlanBadge, Time } from "../ui/bits";
import { Field, FormDialog } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import { Page } from "../ui/Shell";
import type { ActOnPlan, PlaceKey, Plan, PlanChange, PlanItem, Step } from "../wire";
import {
  agentId,
  evidenceWords,
  fullTime,
  holdOffers,
  holdWords,
  isOver,
  itemStates,
  type PlanOffer,
  personName,
  stepKinds,
  stepStanding,
  stepState,
  usedWords,
} from "../words";

export type HeldPlan = Extract<Plan, { stage: "held" }>;

export function PlanPage({ id }: { id: number }) {
  const answer = useQuery(queries.plan(id));
  const plan = answer.data;
  const name = plan ? `Plan of ${personName(plan.operator)}` : "Plan";

  return (
    <Page
      title={name}
      back={hrefTo({ view: "agents", agent: plan ? agentId(plan.operator) : null })}
    >
      <Loaded answer={answer}>
        {(held) => (
          <div class="plan">
            <About plan={held} />
            {held.stage === "held" && (
              <section class="hold" aria-label="Waits for an answer">
                <Hold plan={held} />
              </section>
            )}
            <Steps plan={held} />
            {!isOver(held) && <StopPlan plan={held} />}
          </div>
        )}
      </Loaded>
    </Page>
  );
}

const List = ({ texts }: { texts: readonly string[] }) => (
  <ul>
    {texts.map((text) => (
      <li key={text}>{text}</li>
    ))}
  </ul>
);

function About({ plan }: { plan: Plan }) {
  const { place, operator, tickets, goals } = plan;
  return (
    <section aria-label="About this plan">
      <p class="ticket-state">
        <PlanBadge plan={plan} />
        <a href={hrefTo({ view: "agents", agent: agentId(operator) })}>{personName(operator)}</a>
        {tickets.map((number) => (
          <a key={number} href={hrefTo({ view: "ticket", place, number })}>
            #{number}
          </a>
        ))}
        <span class="quiet">
          changed <Time at={plan.updated_at}>{fullTime(plan.updated_at)}</Time>
        </span>
      </p>
      {plan.stage === "stopped" && <Markdown text={plan.why} place={place} />}
      <h2>Goals</h2>
      <List texts={goals} />
    </section>
  );
}

/** Why a plan does not go on, with the answers that fit. */
export function Hold({ plan }: { plan: HeldPlan }) {
  const { because, place } = plan;
  const step = plan.steps.find((one) => one.ended === null);
  const declined = step?.items.filter((item) => item.state === "declined" && mustFix(item)) ?? [];
  const unsettled = step?.items.filter((item) => item.state === "open") ?? [];
  return (
    <>
      <p>
        <strong>{holdWords[because.kind]}</strong>
      </p>
      {because.kind === "check_failed" && <p>{because.why}</p>}
      {because.kind === "change_asked" && (
        <Change change={because.change} plan={plan} criteria={step?.criteria ?? []} />
      )}
      {because.kind === "declined" && <Findings items={declined} place={place} />}
      {because.kind === "not_settled" && <Findings items={unsettled} place={place} />}
      <PlanButtons plan={plan} hold={plan.hold} offers={holdOffers(because)} />
    </>
  );
}

const mustFix = ({ id }: PlanItem) => id.startsWith("B");

function Change({
  change,
  plan,
  criteria,
}: {
  change: PlanChange;
  plan: Plan;
  criteria: readonly string[];
}) {
  return (
    <>
      <Markdown text={change.reason} place={plan.place} />
      {change.goals && <Instead name="goals" now={plan.goals} then={change.goals} />}
      {change.criteria && (
        <Instead name="criteria for this step" now={criteria} then={change.criteria} />
      )}
      {change.later_steps && (
        <>
          <h3>The steps after this one would be</h3>
          {change.later_steps.length === 0 && <p>None.</p>}
          {change.later_steps.map((step) => (
            <div key={step.goal}>
              <p>
                {stepKinds[step.kind]}: {step.goal}
              </p>
              <List texts={step.criteria} />
            </div>
          ))}
        </>
      )}
    </>
  );
}

const Instead = ({
  name,
  now,
  then,
}: {
  name: string;
  now: readonly string[];
  then: readonly string[];
}) => (
  <>
    <h3>The {name} now</h3>
    <List texts={now} />
    <h3>The {name} it wants</h3>
    <List texts={then} />
  </>
);

const Steps = ({ plan }: { plan: Plan }) => (
  <section aria-label="Steps">
    <h2>Steps</h2>
    <ol class="steps">
      {plan.steps.map((step, index) => {
        const standing = stepStanding(plan, index);
        const open = standing === "open";
        const tint = open ? `plan-${plan.stage}` : `step-${standing}`;
        return (
          // A step has no name of its own, and one that opens or ends is drawn anew: folded, unless it is the open one.
          <li key={`${index} ${open}`} class="step" aria-current={open ? "step" : undefined}>
            <details open={open}>
              <summary>
                {index + 1}. {step.goal}{" "}
                <span class={`state ${tint}`}>{stepState(plan, index)}</span>
              </summary>
              <StepBody step={step} place={plan.place} />
            </details>
          </li>
        );
      })}
    </ol>
  </section>
);

function StepBody({ step, place }: { step: Step; place: PlaceKey }) {
  const { kind, criteria, result, looks, items, checks, ended } = step;
  return (
    <div class="step-body">
      <p class="quiet">
        {stepKinds[kind]}
        {looks > 0 && ` · checked ${looks === 1 ? "once" : `${looks} times`}`}
      </p>
      <h3>Criteria</h3>
      <List texts={criteria} />
      {result && (
        <>
          <h3>What the Operator says it did</h3>
          <Markdown text={result} place={place} />
        </>
      )}
      {items.length > 0 && (
        <>
          <h3>What the Checker found</h3>
          <Findings items={items} place={place} />
        </>
      )}
      {checks.length > 0 && (
        <>
          <h3>What its checks used</h3>
          <ol>
            {checks.map(({ number, used }) => (
              <li key={number}>{used.map(usedWords).join(", ") || "The engine did not say."}</li>
            ))}
          </ol>
        </>
      )}
      {ended?.how === "approved" && ended.text && (
        <>
          <h3>Why it was let through</h3>
          <Markdown text={ended.text} place={place} />
        </>
      )}
    </div>
  );
}

const Findings = ({ items, place }: { items: readonly PlanItem[]; place: PlaceKey }) => (
  <ul class="findings">
    {items.map((item) => (
      <li key={item.id}>
        <p>
          <strong>{item.id}</strong> {mustFix(item) ? "Must be fixed" : "Suggestion"} ·{" "}
          {itemStates[item.state]}
        </p>
        <Markdown text={item.text} place={place} />
        {item.evidence && (
          <>
            <h3>{evidenceWords[item.evidence.seen]}</h3>
            {item.evidence.how && <Markdown text={item.evidence.how} place={place} />}
          </>
        )}
        {"answer" in item && (
          <>
            <h3>The Operator</h3>
            <Markdown text={item.answer} place={place} />
          </>
        )}
        {item.remark && (
          <>
            <h3>The Checker, on a later look</h3>
            <Markdown text={item.remark} place={place} />
          </>
        )}
      </li>
    ))}
  </ul>
);

const STOP: PlanOffer = { action: "stop", name: "Stop this plan", needsText: true };

const StopPlan = ({ plan }: { plan: Plan }) => (
  <PlanButtons plan={plan} hold={null} offers={[STOP]} />
);

function PlanButtons({
  plan,
  hold,
  offers,
}: {
  plan: Plan;
  hold: number | null;
  offers: readonly PlanOffer[];
}) {
  // The hold is kept from when the form was opened. The plan can be held for something else by the time it is sent.
  const [open, setOpen] = useState<{ offer: PlanOffer; hold: number | null } | null>(null);
  return (
    <div class="buttons">
      {offers.map((offer) => (
        <button
          key={offer.action}
          type="button"
          class="button"
          onClick={() => setOpen({ offer, hold })}
        >
          {offer.name}
        </button>
      ))}
      {open && <AnswerDialog plan={plan} {...open} onClose={() => setOpen(null)} />}
    </div>
  );
}

function AnswerDialog({
  plan,
  offer,
  hold,
  onClose,
}: {
  plan: Plan;
  offer: PlanOffer;
  hold: number | null;
  onClose: () => void;
}) {
  const { id, place } = plan;
  const { action, name, needsText } = offer;
  const [words, setWords] = useDraft(`plan:${id}:${hold ?? "stop"}`);

  async function submit() {
    const text = words.text.trim();
    let answer: ActOnPlan;
    if (action === "stop") answer = { action, text };
    else if (hold === null) throw new Error("This plan is not held. Close this and look again.");
    else if (action === "refuse") answer = { action, hold, text };
    else answer = { action, hold, ...(text && { text }) };
    try {
      await mayBeLost(api.actOnPlan(id, answer), "Look at the plan");
    } finally {
      planMoved(place, id);
    }
    setWords({ text: "" });
  }

  return (
    <FormDialog title={name} submit={name} onSubmit={submit} onClose={onClose}>
      {action === "stop" && <p>What was done so far stays in the working copy.</p>}
      <Field
        label={needsText ? "What to tell the Operator" : "What to tell the Operator, if anything"}
      >
        <textarea
          rows={3}
          required={needsText}
          value={words.text}
          onInput={(event) => setWords({ text: event.currentTarget.value })}
        />
      </Field>
    </FormDialog>
  );
}
