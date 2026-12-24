//! Does what an agent's tool call says, as that agent. A call that is sent again does nothing twice: what it writes
//! carries a key made from the session and the call.

use super::heading;
use crate::{now, random};
use boathouse_domain::tickets::TicketNumber;
use boathouse_domain::{Caller, PlaceKey, SessionId};
use boathouse_engine::tools::{Call, ReadPosts, Where};
use boathouse_engine::wire::ToolResult;
use boathouse_protocol::{FileTicket, WritePost};
use boathouse_store::{Store, StoreError, TicketFilter, call_key};
use serde::Serialize;
use serde_json::json;

pub(super) fn run(
    store: &Store,
    session: &SessionId,
    caller: &Caller,
    call: &str,
    wanted: Call,
) -> Result<ToolResult, StoreError> {
    let answer = |text, failed| Ok(ToolResult { text, failed });
    match act(store, session, caller, call, wanted) {
        Ok(text) => answer(text, false),
        // For the agent, which can do something about it. Anything else is ours, and the session asks again.
        Err(StoreError::Refused(refusal)) => answer(refusal.message, true),
        Err(broken) => Err(broken),
    }
}

fn act(
    store: &Store,
    session: &SessionId,
    caller: &Caller,
    call: &str,
    wanted: Call,
) -> Result<String, StoreError> {
    let place = store
        .place_of(caller)?
        .ok_or_else(|| StoreError::Broken("a session without a place".to_owned()))?;
    let key = call_key(session, call);
    match wanted {
        Call::ListTickets(wanted) => {
            let filter = TicketFilter {
                place: Some(place),
                states: wanted.states,
                label: wanted.label,
                limit: None,
            };
            store.tickets(caller, &filter).map(|found| text(&found))
        }
        Call::ReadTicket(number) => store.ticket(caller, &place, number).map(|t| text(&t)),
        Call::FileTicket(wanted) => {
            let wanted = FileTicket {
                place,
                title: wanted.title,
                body: wanted.body,
                parent: wanted.parent,
                waits_for: wanted.waits_for,
                labels: wanted.labels,
                key: Some(key),
            };
            let filed = store.file_ticket(caller, &wanted, random(), now())?;
            Ok(format!("Filed as ticket {}.", filed.number))
        }
        Call::EditTicket(number, wanted) => store
            .edit_ticket(caller, &place, number, &wanted, random(), now())
            .map(|ticket| text(&ticket)),
        Call::ActOnTicket(number, wanted) => {
            let ticket =
                store.act_on_ticket_once(caller, &place, number, &wanted, Some(&key), now())?;
            Ok(format!("Ticket {number} is {}.", ticket.state.as_str()))
        }
        Call::ReadPosts(ReadPosts::New) => {
            let posts = store.take_new(session, call, now())?;
            if posts.is_empty() {
                return Ok("There are no new posts for you.".to_owned());
            }
            let posts: Vec<String> = posts
                .iter()
                .map(|post| format!("[{}]\n{}", heading(post), post.text))
                .collect();
            Ok(posts.join("\n\n"))
        }
        Call::ReadPosts(ReadPosts::In { at, before }) => {
            let id = conversation(store, caller, &place, &at)?;
            store.posts(caller, id, before, None).map(|page| {
                // The conversation around them says nothing the agent did not ask for by name.
                text(&json!({"posts": page.posts, "older": page.older}))
            })
        }
        Call::Post(wanted) => {
            let id = conversation(store, caller, &place, &wanted.at)?;
            let post = WritePost {
                text: wanted.text,
                key: Some(key),
                mentions: Vec::new(),
            };
            store.write_post(caller, id, &post, now())?;
            Ok("Posted.".to_owned())
        }
        Call::AskPerson(wanted) => {
            let id = match &wanted.at {
                Some(at) => conversation(store, caller, &place, at)?,
                None => store.own_line(session)?,
            };
            let post = WritePost {
                text: wanted.text,
                key: Some(key),
                mentions: Vec::new(),
            };
            store.ask(caller, id, &post, now())?;
            Ok("Asked. The answer starts a turn of yours.".to_owned())
        }
    }
}

fn conversation(
    store: &Store,
    caller: &Caller,
    place: &PlaceKey,
    at: &Where,
) -> Result<i64, StoreError> {
    match at {
        Where::Ticket(number) => ticket_conversation(store, caller, place, *number),
        Where::Channel(name) => store.channel(caller, place, name),
    }
}

fn ticket_conversation(
    store: &Store,
    caller: &Caller,
    place: &PlaceKey,
    number: TicketNumber,
) -> Result<i64, StoreError> {
    let found = store.ticket(caller, place, number)?;
    Ok(found.ticket.conversation_id)
}

fn text(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("the wire shapes write as JSON")
}
