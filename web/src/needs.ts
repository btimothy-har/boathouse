import type { AgentId, OpenAsk, WaitingResponse } from "./wire";
import { agentId } from "./words";

/** What the lists mark as waiting for the person. */
export interface Needs {
  /** How many open questions there are in each channel. */
  channels: Map<number, number>;
  /** Agents that are blocked or have failed. */
  stuck: Set<AgentId>;
}

export function needsOf(waiting: WaitingResponse | undefined): Needs {
  const needs: Needs = { channels: new Map(), stuck: new Set() };
  for (const { conversation } of waiting?.asks ?? []) {
    const { id, kind } = conversation;
    if (kind === "channel") needs.channels.set(id, (needs.channels.get(id) ?? 0) + 1);
  }
  for (const { person, state } of waiting?.agents ?? []) {
    const id = agentId(person);
    if (id && (state === "blocked" || state === "failed")) needs.stuck.add(id);
  }
  return needs;
}

/** What an agent asked outside the channels, by the conversation that an answer goes to. */
export function askedBy(id: AgentId, waiting: WaitingResponse | undefined): OpenAsk[][] {
  const found = new Map<number, OpenAsk[]>();
  for (const ask of waiting?.asks ?? []) {
    if (ask.conversation.kind === "channel" || agentId(ask.post.author) !== id) continue;
    found.set(ask.conversation.id, [...(found.get(ask.conversation.id) ?? []), ask]);
  }
  return [...found.values()];
}
