import type { AgentId, WaitingResponse } from "./wire";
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
