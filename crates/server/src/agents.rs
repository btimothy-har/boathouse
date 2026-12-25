//! What a running session says to the server, and what it is told. `docs/engines.md` describes the exchange.
//!
//! A session repeats a request until it is answered, so each of these can come twice. Nothing here answers with a
//! refusal that asking again would not change, except that the session was ended.

mod recap;
mod tools;

pub(crate) use tools::Calls;

use crate::answer::{ApiError, Body};
use crate::sign_in::SignedIn;
use crate::{App, now, random};
use axum::Json;
use axum::extract::{DefaultBodyLimit, FromRequestParts, State};
use axum::http::request::Parts;
use axum::routing::{MethodRouter, post};
use boathouse_domain::scratchpad::MAX_STANDING;
use boathouse_domain::tickets::UpdateKind;
use boathouse_domain::{Caller, DockId, SessionId, TokenId, deliveries, fleet};
use boathouse_engine::wire::{
    self, Ask, Brief, Delivery, Ending, Guard, LONGEST_WAIT_SECONDS, Mark, Next, Opened, Reminder,
    Taken, ToolCall, ToolResult, TurnEnded, Typed,
};
use boathouse_engine::{Role, tools as offered};
use boathouse_protocol::{ConversationKind, Person};
use boathouse_store::{Ended, EntrySearch, Handed, Next as Due, Store, StoreError, TokenKind};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;

/// A turn's last words come whole, as does what a person typed, and refusing long ones would make the session send them
/// for ever.
const MAX_REPORT: usize = 8 * 1024 * 1024;

pub(crate) fn routes() -> [(&'static str, MethodRouter<App>); 7] {
    [
        (wire::SESSION, post(session)),
        (wire::NEXT, post(next)),
        (wire::TAKEN, post(taken)),
        (
            wire::TYPED,
            post(typed).layer(DefaultBodyLimit::max(MAX_REPORT)),
        ),
        (
            wire::TURN_ENDED,
            post(turn_ended).layer(DefaultBodyLimit::max(MAX_REPORT)),
        ),
        (wire::COMPACTED, post(compacted)),
        (wire::TOOL, post(tool)),
    ]
}

/// A running session, by its key.
pub(crate) struct Running {
    token: TokenId,
    session: SessionId,
    caller: Caller,
}

impl Running {
    fn role(&self) -> Role {
        match self.caller {
            Caller::Skipper { .. } => Role::Skipper,
            Caller::Human | Caller::Dockmaster { .. } => Role::Dockmaster,
        }
    }
}

impl FromRequestParts<App> for Running {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, ApiError> {
        let SignedIn(credential) = SignedIn::from_request_parts(parts, app).await?;
        match credential.kind {
            TokenKind::Session(session) => Ok(Self {
                token: credential.token,
                session,
                caller: credential.caller,
            }),
            TokenKind::Key | TokenKind::Browser => Err(ApiError::forbidden(
                "only an agent's session may use this route",
            )),
        }
    }
}

fn rules(role: Role) -> &'static str {
    match role {
        Role::Dockmaster => include_str!("../prompts/dockmaster.md"),
        Role::Skipper => include_str!("../prompts/skipper.md"),
    }
}

/// What the person wants to hold from now on, to stand after the role's rules at every turn.
fn standing_rules(store: &Store, caller: &Caller, dock: &DockId) -> Result<String, StoreError> {
    let search = EntrySearch {
        standing_rules_only: true,
        limit: Some(MAX_STANDING),
        ..EntrySearch::default()
    };
    let found = store.search_entries(caller, dock, &search)?.entries;
    if found.is_empty() {
        return Ok(String::new());
    }
    let mut said =
        "\nThe standing rules of this place, by their number in the scratchpad:\n".to_owned();
    for entry in found.iter().rev() {
        let text = entry.text.replace('\n', "\n  ");
        said.push_str(&format!("\n- [{}] {text}", entry.id));
    }
    said.push('\n');
    Ok(said)
}

/// Or an agent takes what it does not see for something that the repository does not have.
const ONLY_SOME_FOLDERS: &str = "
Your checkout may have only some of the repository's folders. `git ls-tree -r --name-only HEAD` lists all files, and
`git sparse-checkout add FOLDER` brings a folder in.
";

async fn session(
    State(app): State<App>,
    running: Running,
    Body(opened): Body<Opened>,
) -> Result<Json<Brief>, ApiError> {
    let role = running.role();
    let (caller, session) = (running.caller.clone(), running.session.clone());
    let machine = std::sync::Arc::clone(&app.crew.machine);
    let (copy, standing, goes_on) = app
        .store(move |store| {
            let goes_on = store.open_session(&session, &opened.conversation.0, now())?;
            let (copy, place, mut standing) = match &caller {
                Caller::Skipper { agent, .. } => {
                    let agent = store.agent(agent)?;
                    (agent.copy, Some(agent.place), String::new())
                }
                Caller::Dockmaster { agent, dock } => {
                    let place = store.agent(agent)?.place;
                    (None, Some(place), standing_rules(store, &caller, dock)?)
                }
                Caller::Human => (None, None, String::new()),
            };
            if place.is_some_and(|place| machine.has_only_some_folders(&place)) {
                standing.insert_str(0, ONLY_SOME_FOLDERS);
            }
            Ok((copy, standing, goes_on))
        })
        .await?;
    let state = match goes_on {
        true => where_it_stands(app, running).await?,
        false => None,
    };
    Ok(Json(Brief {
        rules: format!("{}{standing}", rules(role)),
        tools: offered::of(role),
        guards: vec![guard(role, copy.map(|copy| copy.path.into()))],
        state,
    }))
}

/// Everybody may write what they throw away again.
fn guard(role: Role, copy: Option<PathBuf>) -> Guard {
    let temporary = [std::env::temp_dir(), PathBuf::from("/tmp")];
    Guard::WritesOnlyIn {
        folders: copy.into_iter().chain(temporary).collect(),
        reason: match role {
            Role::Skipper => "You change files only in your own working copy, or in the temporary folder.",
            Role::Dockmaster => {
                "A dockmaster changes no files. File a ticket and assign it to a boat, or give small work to a \
                 subagent in an isolated copy."
            }
        }
        .to_owned(),
    }
}

/// Said with the number of updates that wait.
const READ_LATER: &str =
    "Finish with the person first, news can wait. Then read them with read_posts.";

async fn next(
    State(app): State<App>,
    running: Running,
    Body(ask): Body<Ask>,
) -> Result<Json<Next>, ApiError> {
    let holding: Vec<String> = ask.holding.into_iter().map(String::from).collect();
    let deadline = tokio::time::sleep(Duration::from_secs(LONGEST_WAIT_SECONDS));
    tokio::pin!(deadline);
    // Watching starts before reading, so a post in between is seen by one of the two.
    let mut changed = app.changed.subscribe();
    let mut signed_out = app.signed_out.subscribe();
    let mut stopping = app.stopping.clone();
    loop {
        changed.borrow_and_update();
        let (token, session, holding) = (
            running.token.clone(),
            running.session.clone(),
            holding.clone(),
        );
        let found = app
            .store(move |store| {
                if !store.still_valid(&token, now())? {
                    return Ok(None);
                }
                let mark = Mark::mint(random());
                store
                    .next_post(&session, &holding, mark.as_str(), now())
                    .map(Some)
            })
            .await?
            .ok_or_else(|| ApiError::unauthorized("this session was ended"))?;
        let look_again = match found {
            Due::Post(handed) => return delivery(&handed).map(|post| Json(Next::Post(post))),
            Due::Waiting { mark, about } => {
                let mark = Mark::try_from(mark).map_err(ApiError::internal)?;
                let mut line = deliveries::count_line(&about);
                if let Some(boats) = boats_line(app.clone(), running.caller.clone()).await? {
                    line = format!("{line}. {boats}");
                }
                let line = format!("{line}. {READ_LATER}");
                let line = Delivery::new(mark, "from Boathouse", &line);
                return Ok(Json(Next::Post(line)));
            }
            Due::At(at) => u64::try_from(at - now()).unwrap_or(0),
            Due::Nothing => LONGEST_WAIT_SECONDS * 1000,
        };
        let waited = tokio::select! {
            () = tokio::time::sleep(Duration::from_millis(look_again)) => true,
            () = &mut deadline => false,
            _ = stopping.wait_for(|stop| *stop) => false,
            seen = changed.changed() => seen.is_ok(),
            seen = signed_out.changed() => seen.is_ok(),
        };
        if !waited {
            return Ok(Json(Next::Nothing));
        }
    }
}

/// How many boats of a dockmaster are how, as they are when it is told.
async fn boats_line(app: App, caller: Caller) -> Result<Option<String>, ApiError> {
    let Caller::Dockmaster { agent, .. } = caller else {
        return Ok(None);
    };
    tokio::task::spawn_blocking(move || {
        let boats = app.crew.boats(&app.store.agent(&agent)?.place)?;
        Ok(fleet::boats_line(
            boats.into_iter().map(|(_, how)| how).collect(),
        ))
    })
    .await
    .map_err(|_| ApiError::internal("a request panicked"))?
}

fn delivery(handed: &Handed) -> Result<Delivery, ApiError> {
    let mark = Mark::try_from(handed.mark.clone()).map_err(ApiError::internal)?;
    Ok(Delivery::new(mark, &heading(handed), &handed.text))
}

/// Who wrote a post and where, on one line and in our own words.
fn heading(handed: &Handed) -> String {
    let from = name(&handed.author);
    let at = match &handed.about {
        ConversationKind::Channel { name, .. } => format!("in #{name}"),
        ConversationKind::Ticket { number, .. } => format!("in ticket {number}"),
        ConversationKind::Direct { .. } => "in your direct line".to_owned(),
    };
    let what = handed.change.map_or("", doing);
    format!("from {from}, {at}{what}")
}

fn name(person: &Person) -> String {
    match person {
        Person::Human => "the person".to_owned(),
        Person::Program => "Boathouse".to_owned(),
        Person::Dockmaster { .. } => "the dockmaster".to_owned(),
        // An agent may have chosen the name, and this line has to stay one line.
        Person::Skipper { boat, .. } => {
            let plain = boat.name.chars().filter(|c| !c.is_control());
            format!("the skipper of {}", plain.collect::<String>())
        }
    }
}

/// What the author did with these words, when they were more than words.
fn doing(change: UpdateKind) -> &'static str {
    match change {
        UpdateKind::Filed => ", filing it",
        UpdateKind::Promote => ", putting it into the queue",
        UpdateKind::Rerank => ", moving it in the queue",
        UpdateKind::Claim => ", claiming it",
        UpdateKind::Takeover => ", claiming it from its holder",
        UpdateKind::Block => ", marking it as blocked",
        UpdateKind::Done => ", finishing it",
        UpdateKind::Release | UpdateKind::ReleaseSessionEnd => ", releasing it to the queue",
        UpdateKind::Return => ", returning it to the queue",
        UpdateKind::Close => ", closing it",
    }
}

async fn taken(
    State(app): State<App>,
    running: Running,
    Body(taken): Body<Taken>,
) -> Result<Json<Value>, ApiError> {
    app.store(move |store| store.take(&running.session, taken.mark.as_str(), now()))
        .await?;
    Ok(Json(json!({})))
}

async fn typed(
    State(app): State<App>,
    running: Running,
    Body(typed): Body<Typed>,
) -> Result<Json<Value>, ApiError> {
    app.store(move |store| store.typed(&running.session, &typed.key, &typed.text, now()))
        .await?;
    Ok(Json(json!({})))
}

async fn turn_ended(
    State(app): State<App>,
    running: Running,
    Body(report): Body<TurnEnded>,
) -> Result<Json<Value>, ApiError> {
    app.store(move |store| {
        let posts: Vec<&str> = report.posts.iter().map(Mark::as_str).collect();
        let ended = Ended {
            posts: &posts,
            how: match report.how {
                Ending::Finished => deliveries::Ending::Finished,
                Ending::Stopped => deliveries::Ending::Stopped,
                Ending::Failed => deliveries::Ending::Failed,
            },
            last_words: report.answer.as_deref(),
        };
        store.end_turn(&running.session, &ended, now())
    })
    .await?;
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
struct Nothing {}

async fn compacted(
    State(app): State<App>,
    running: Running,
    Body(Nothing {}): Body<Nothing>,
) -> Result<Json<Reminder>, ApiError> {
    let text = where_it_stands(app, running).await?;
    Ok(Json(Reminder { text }))
}

/// Off the threads that serve requests, since what a boat does is asked of the machine.
async fn where_it_stands(app: App, running: Running) -> Result<Option<String>, ApiError> {
    tokio::task::spawn_blocking(move || recap::of(&app, &running))
        .await
        .map_err(|_| ApiError::internal("a request panicked"))?
}

async fn tool(
    State(app): State<App>,
    running: Running,
    Body(call): Body<ToolCall>,
) -> Result<Json<ToolResult>, ApiError> {
    let read = offered::read(running.role(), &call);
    let result = match read {
        Err(text) => ToolResult { text, failed: true },
        Ok(wanted) => {
            // Off the threads that serve requests, since some of these wait for the machine.
            tokio::task::spawn_blocking(move || {
                let from = tools::From {
                    session: &running.session,
                    caller: &running.caller,
                    call: &call.call,
                };
                tools::run(&app, &from, wanted)
            })
            .await
            .map_err(|_| ApiError::internal("a request panicked"))??
        }
    };
    Ok(Json(result))
}
