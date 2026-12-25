import type { ActOnTicket, Ticket, TicketState } from "./wire";
import { offersFor, type TicketOffer } from "./words";

/** What dropping a ticket on a column does: it goes through at once, or asks for words first. */
export type Drop = { act: ActOnTicket } | { ask: TicketOffer };

type Queued = Pick<Ticket, "worksite" | "number" | "rank">;

/**
 * The rank that puts a ticket right behind what is above the gap at `index` in the column. A column may show several
 * worksites, or only some of a worksite's tickets, and each worksite has a queue of its own.
 */
export function rankAt(ticket: Queued, column: readonly Queued[], index: number): number {
  const isOther = (one: Queued) => one.worksite === ticket.worksite && one.number !== ticket.number;
  // Those behind the ticket move up by one when it leaves its spot.
  const without = (rank: number) => (ticket.rank !== null && ticket.rank < rank ? rank - 1 : rank);
  const above = column.slice(0, index).findLast(isOther);
  if (above?.rank) return without(above.rank) + 1;
  const below = column.slice(index).find(isOther);
  return below?.rank ? without(below.rank) : 1;
}

/** `null` where the person cannot put it. Work that an agent holds is not taken from it by a drag. */
export function dropOn(ticket: Ticket, to: TicketState, rank: number): Drop | null {
  if (ticket.state === to && to !== "ready") return null;
  const offers = offersFor(ticket);
  const has = (action: TicketOffer["action"]) => offers.find((one) => one.action === action);
  const ask = (action: TicketOffer["action"]): Drop | null => {
    const offer = has(action);
    return offer ? { ask: offer } : null;
  };
  switch (to) {
    case "new":
      return null;
    case "ready":
      if (has("promote")) return { act: { action: "promote", rank } };
      if (has("rerank")) return { act: { action: "rerank", rank } };
      if (has("return")) return { act: { action: "return", rank } };
      return ask("release");
    case "claimed":
      return has("claim") ? { act: { action: "claim" } } : null;
    case "blocked":
      return ask("block");
    case "done":
      return ask("finish");
    case "closed":
      return ask("close");
  }
}
