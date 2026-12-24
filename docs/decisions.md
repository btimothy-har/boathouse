# Decisions

Short entries, newest last. An open one says what the code does meanwhile.

## 1. Rules are pure functions

Every rule about tickets, the scratchpad and identities lives in `crates/domain` and takes everything it needs as
arguments, the time included. The store loads facts, asks the rule, and writes what it answers in the same transaction.
Airport kept rules inside its SQL and route code, so testing one needed a server.

## 2. Callers name the action, not the state they expect

A request says `claim` or `release`. It never says "the ticket is claimed, and here is a note", because the ticket may
have moved since. In airport a note written on a ticket that had just been released claimed it for whoever wrote it.

## 3. The queue is one list

A ready ticket's rank is its position in the whole queue, rewritten together. In airport a released ticket got its old
number back, next to whichever ticket had it by then.

## 4. Undoing an assignment checks the assignment, nothing else

Each assignment has a serial. Undoing one works only while that serial still stands. Airport compared the ticket's last
change time, so moving any other ticket in the queue stopped the undo.

## 5. Notes are not ticket updates

Talking about a ticket is a post in its conversation and never touches the ticket. Only a named action does.

Posts and ticket changes share one timeline and one id sequence, so their order is never a guess. Channels are for the
person and the Dockmaster. A Skipper talks in its place's tickets.

## 6. Who someone is travels as fields

Airport packed holders into text such as `dock/boat@terminal`, and every reader took it apart again. Boathouse sends
`kind` and ids, and each screen decides how to show them.

## 7. Tickets, labels and waits belong to a place

Ticket numbers count from 1 in each place, and a ticket can only wait for tickets in the same place. Airport shared one
count and one set of labels between all repositories.

## 8. One binary

The server, the command line, the web app, the prompts and the engine adapters ship as one file. Database changes are
numbered migrations that run at start, and a binary refuses a database newer than itself.

## 9. A write can be sent twice

A client may give a post or a new ticket a key of its own. Sending the same key again answers with what was written the
first time, so a client that lost the answer, for example because the server was killed, can always send again.

## Open

- **Claiming a ticket that is assigned to another boat.** Allowed, as in airport: an assignment is guidance, not a
  lock. A test named `any_boat_in_the_place_may_claim_a_ticket_assigned_to_another` pins it.
- **A person releasing what an agent holds.** Refused for a single ticket, as in airport. Ending the agent's session
  releases everything it holds.
- **Which machine a place is on.** A place is named by its path alone, so two machines with the same path would look
  like one place. That is fine while everything runs on one machine.
