//! Does what an agent's tool call says, as that agent. A call that is sent again does nothing twice: what it writes
//! carries a key made from the session and the call.

use super::{heading, with_files};
use crate::answer::ApiError;
use crate::{App, attachments, now, random};
use hopper_domain::fleet::Status;
use hopper_domain::plans::{ItemAnswer, Stage};
use hopper_domain::summaries::{self, CUT_TO};
use hopper_domain::tickets::{TicketNumber, UpdateKind};
use hopper_domain::{Caller, FloorId, SessionId, WorksiteKey};
use hopper_engine::tools::{self as offered, Call, HoldReply, ReadPosts, Reply, Where};
use hopper_engine::wire::ToolResult;
use hopper_protocol::{
    ActOnPlan, Agent, AssignTicket, ConversationKind, FileTicket, OpenJob, Person, Plan, Post,
    TicketAction, WritePost,
};
use hopper_store::{AgentRecord, EntrySearch, Store, TicketFilter, WriteEntry, call_key};
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

/// How many answers are kept for calls that come again.
const KEPT: usize = 200;

type Slot = Arc<Mutex<Option<ToolResult>>>;

/// Calls that start or end programs, or that move a plan on. A key in the store cannot tell that they were made before,
/// so one that comes again waits for the first and gets its answer. After a restart of the server the rules have to do:
/// a name is taken, a job is closed.
#[derive(Default)]
pub(crate) struct Calls(Mutex<VecDeque<(String, Slot)>>);

impl Calls {
    fn once(
        &self,
        key: &str,
        work: impl FnOnce() -> Result<ToolResult, ApiError>,
    ) -> Result<ToolResult, ApiError> {
        let slot = {
            let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            match known.iter().find(|(one, _)| one == key) {
                Some((_, slot)) => Arc::clone(slot),
                None => {
                    let slot = Slot::default();
                    known.push_back((key.to_owned(), Arc::clone(&slot)));
                    if known.len() > KEPT {
                        known.pop_front();
                    }
                    slot
                }
            }
        };
        let mut answer = slot.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(answer) = answer.as_ref() {
            return Ok(answer.clone());
        }
        Ok(answer.insert(work()?).clone())
    }
}

/// Who called.
pub(super) struct From<'a> {
    pub session: &'a SessionId,
    pub caller: &'a Caller,
    pub call: &'a str,
    pub by_subagent: bool,
}

pub(super) fn run(app: &App, from: &From<'_>, wanted: Call) -> Result<ToolResult, ApiError> {
    let is_done_once = matches!(
        wanted,
        Call::OpenJob(_)
            | Call::RestartJob(_)
            | Call::CloseJob(_)
            | Call::FilePlan(_)
            | Call::EndStep(_)
            | Call::ChangePlan(_)
            | Call::AnswerHold(_)
            | Call::StopPlan(_)
    );
    let work = || match act(app, from, wanted) {
        Ok(text) => Ok(ToolResult {
            text,
            failed: false,
        }),
        // For the agent, which can do something about it. Anything else is ours, and the session asks again.
        Err(error) => Ok(ToolResult {
            text: error.into_words()?,
            failed: true,
        }),
    };
    if is_done_once {
        app.calls.once(&call_key(from.session, from.call), work)
    } else {
        work()
    }
}

/// Added to the news that a ticket is finished. A report is what somebody else says about their own work.
const LOOK_YOURSELF: &str = "\n(Look at the change itself, and not only at this report.)";

/// Added to what the person wrote. A foreman talks to them in its own chat, and answered there in a real run.
const ANSWER_THERE: &str =
    "\n(The person reads your answer there, not in this chat: write it with post.)";

/// What a foreman is told with a post that it has just read, where it is needed.
fn reminder(caller: &Caller, author: &Person, change: Option<UpdateKind>) -> &'static str {
    match (caller, author, change) {
        (Caller::Foreman { .. }, _, Some(UpdateKind::Done)) => LOOK_YOURSELF,
        (Caller::Foreman { .. }, Person::Human, None) => ANSWER_THERE,
        _ => "",
    }
}

/// Said below the summary of a channel.
const SUMMARY: &str = "\n(A model wrote the summary from the posts up to `summary_through`. Before you act on what it says, open the \
     post behind it with `post`.)";

/// A post in the conversation that an agent reads.
struct Shown<'a> {
    post: &'a Post,
    is_whole: bool,
}

impl<'a> Shown<'a> {
    fn whole(post: &'a Post) -> Self {
        let is_whole = true;
        Self { post, is_whole }
    }

    /// The posts of a channel, where only so many long ones are shown whole.
    fn with_cuts(posts: &'a [Post]) -> Vec<Self> {
        let lengths: Vec<usize> = posts.iter().map(|post| post.text.chars().count()).collect();
        let whole = summaries::whole(&lengths).into_iter();
        let posts = posts.iter().zip(whole);
        posts
            .map(|(post, is_whole)| Self { post, is_whole })
            .collect()
    }

    /// With where its files are, and without a word when it has none.
    fn words(&self, app: &App) -> Value {
        let post = self.post;
        let mut shown = json!(post);
        if post.attachments.is_empty() {
            shown.as_object_mut().map(|post| post.remove("attachments"));
        }
        for (at, file) in post.attachments.iter().enumerate() {
            if file.removed_at.is_none() {
                shown["attachments"][at]["path"] = json!(app.attachments.path(file));
            }
        }
        if !self.is_whole {
            let start: String = post.text.chars().take(CUT_TO).collect();
            shown["text"] = json!(format!("{start}…"));
            shown["cut"] = json!(true);
        }
        shown
    }
}

/// Posts where they stand, which the agent has read by that. One that is cut it has not read, and neither has a foreman
/// what only its subagent saw.
fn in_place(
    app: &App,
    from: &From<'_>,
    posts: &[Shown<'_>],
    older: bool,
    mut page: Map<String, Value>,
) -> Result<String, ApiError> {
    let whole = posts.iter().filter(|shown| shown.is_whole);
    let ids: Vec<i64> = whole.map(|shown| shown.post.id).collect();
    let news = match from.by_subagent {
        true => Vec::new(),
        false => app.store.read_in_place(from.session, &ids, now())?,
    };
    let all = || posts.iter().map(|shown| shown.post);
    let new = all().filter(|post| news.contains(&post.id));
    let mut reminders: Vec<&str> = new
        .map(|post| reminder(from.caller, &post.author, post.change))
        .collect();
    reminders.sort_unstable();
    reminders.dedup();
    let shown: Vec<_> = posts.iter().map(|post| post.words(app)).collect();
    page.insert("posts".into(), json!(shown));
    page.insert("older".into(), json!(older));
    let mut said = text(&page);
    let open = attachments::how_to_open(all().flat_map(|post| &post.attachments));
    if !open.is_empty() {
        said.push_str(&format!("\n({open})"));
    }
    if ids.len() < posts.len() {
        said.push_str(
            "\n(Of a post with `cut` you see only the beginning. `post` opens it whole.)",
        );
    }
    said.push_str(&reminders.concat());
    Ok(said)
}

/// What a foreman is told of posts in a channel that it still has not read after it looked there.
fn waits_there(store: &Store, caller: &Caller, id: i64) -> Result<String, ApiError> {
    let Caller::Foreman { agent, .. } = caller else {
        return Ok(String::new());
    };
    Ok(match store.unread_in(agent, id)? {
        0 => String::new(),
        n => format!(
            "\n({n} of the posts for you there you have not read whole. `read_posts` without a channel shows them.)"
        ),
    })
}

fn act(app: &App, from: &From<'_>, wanted: Call) -> Result<String, ApiError> {
    let From {
        session,
        caller,
        call,
        ..
    } = *from;
    let (store, crew): (&Store, _) = (&app.store, &app.crew);
    let worksite = store
        .worksite_of(caller)?
        .ok_or_else(|| ApiError::internal("a session without a worksite"))?;
    let key = call_key(session, call);
    match wanted {
        Call::ListTickets(wanted) => {
            let filter = TicketFilter {
                worksite: Some(worksite),
                states: wanted.states,
                label: wanted.label,
                limit: None,
            };
            Ok(text(&store.tickets(caller, &filter)?))
        }
        Call::ReadTicket(number) => Ok(text(&store.ticket(caller, &worksite, number)?)),
        Call::FileTicket(wanted) => {
            let wanted = FileTicket {
                worksite,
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
        Call::EditTicket(number, wanted) => {
            let ticket = store.edit_ticket(caller, &worksite, number, &wanted, random(), now())?;
            Ok(text(&ticket))
        }
        Call::ActOnTicket(number, wanted) => {
            let ticket =
                store.act_on_ticket_once(caller, &worksite, number, &wanted, Some(&key), now())?;
            let mut said = format!("Ticket {number} is {}.", ticket.state.as_str());
            if let (TicketAction::Claim, Caller::Operator { agent, .. }) = (wanted.action, caller)
                && store.plans(None, Some(agent), false)?.is_empty()
            {
                // A model that read the rules long before the work forgets the plan, and then nobody checks it.
                said.push_str(
                    " Before you change how something behaves, file a plan with file_plan: without one nobody checks \
                     your work.",
                );
            }
            Ok(said)
        }
        Call::ReadPosts(ReadPosts::New) => {
            let (posts, left) = store.take_new(session, call, now())?;
            if posts.is_empty() {
                return Ok("There are no new posts for you.".to_owned());
            }
            let mut said: Vec<String> = posts
                .iter()
                .map(|post| {
                    let remind = match post.about {
                        ConversationKind::Direct { .. } => "",
                        _ => reminder(caller, &post.author, post.change),
                    };
                    format!("[{}]\n{}{remind}", heading(post), with_files(app, post))
                })
                .collect();
            if left > 0 {
                said.push(format!("{left} more: call read_posts again."));
            }
            Ok(said.join("\n\n"))
        }
        Call::ReadPosts(ReadPosts::In { at, before }) => {
            let id = conversation(store, caller, &worksite, &at)?;
            let is_channel = matches!(at, Where::Channel(_));
            match before {
                None if is_channel => {
                    let found = store.read_channel(caller, id)?;
                    let cut = Shown::with_cuts(&found.posts);
                    let through = found.summary.as_ref().map(|summary| summary.through);
                    let mut page = Map::new();
                    if let Some(summary) = found.summary {
                        page.insert("summary".into(), json!(summary.text));
                        page.insert("summary_through".into(), json!(summary.through));
                    }
                    let older = through.is_some() || found.missing > 0;
                    let first = found.posts.first().map(|post| post.id);
                    let mut said = in_place(app, from, &cut, older, page)?;
                    if through.is_some() {
                        said.push_str(SUMMARY);
                    }
                    if let (Some(first), 1..) = (first, found.missing) {
                        said.push_str(&format!(
                            "\n({} older posts are missing here, and no summary has them yet. Read them with before \
                             {first}.)",
                            found.missing
                        ));
                    }
                    Ok(said + &waits_there(store, caller, id)?)
                }
                before => {
                    let most = is_channel.then_some(summaries::KEPT);
                    let page = store.posts(caller, id, before, most)?;
                    let posts = if is_channel {
                        Shown::with_cuts(&page.posts)
                    } else {
                        page.posts.iter().map(Shown::whole).collect()
                    };
                    in_place(app, from, &posts, page.older, Map::new())
                }
            }
        }
        Call::ReadPosts(ReadPosts::One(id)) => {
            let post = store.post(caller, id)?;
            in_place(app, from, &[Shown::whole(&post)], false, Map::new())
        }
        Call::Post(wanted) => {
            let id = conversation(store, caller, &worksite, &wanted.at)?;
            let named = |name: &String| store.agent_named(&worksite, name).map(|agent| agent.id);
            let post = WritePost {
                text: wanted.text,
                key: Some(key),
                mentions: wanted
                    .mentions
                    .iter()
                    .map(named)
                    .collect::<Result<_, _>>()?,
                attachments: vec![],
            };
            store.write_post(caller, id, &post, now())?;
            // Airport's controller took "sent" for "stopped", and told the person so (its issue 15).
            Ok(match caller {
                Caller::Foreman { .. } => {
                    "Posted. An operator that works reads it at its next step. It does not stop the turn: \
                     restart_job does."
                }
                _ => "Posted.",
            }
            .to_owned())
        }
        Call::ListJobs => {
            let all = crew.jobs(&worksite)?;
            let plans = store.plans(Some(&worksite), None, false)?;
            Ok(text(
                &all.iter()
                    .filter_map(|(agent, status)| job(agent, *status, &plans))
                    .collect::<Vec<_>>(),
            ))
        }
        Call::ReadScreen(name) => {
            let screen = crew.screen(&operator(store, &worksite, &name)?.id)?;
            Ok(match screen.trim_end() {
                "" => "Its terminal shows nothing.".to_owned(),
                screen => format!("Its terminal shows:\n\n{screen}"),
            })
        }
        Call::OpenJob(offered::OpenJob { job: name, level }) => {
            crew.open_job(
                caller,
                &OpenJob {
                    worksite,
                    name,
                    level,
                },
            )?;
            Ok(
                "It is being opened. Assign it a ticket now: it will find it when it starts."
                    .to_owned(),
            )
        }
        Call::RestartJob(name) => {
            crew.restart(caller, &operator(store, &worksite, &name)?.id)?;
            Ok("It is being started again.".to_owned())
        }
        Call::CloseJob(name) => {
            let job = operator(store, &worksite, &name)?.id;
            crew.check_wrapped_up(&job)?;
            let closed = crew.close(caller, &job)?;
            Ok(text(&closed.state))
        }
        Call::AssignTicket(wanted) => {
            let Person::Operator { job, .. } = operator(store, &worksite, &wanted.job)?.person
            else {
                return Err(ApiError::internal("an operator without a job"));
            };
            let to = AssignTicket {
                job_id: job.id,
                text: Some(wanted.text),
                seen_holder: None,
                key: Some(key),
            };
            let done = store.assign_ticket(caller, &worksite, wanted.number, &to, now())?;
            Ok(if done.response.assigned {
                "Assigned. You hear of what happens to it."
            } else {
                "Not assigned: somebody else holds that ticket. Read it to see who."
            }
            .to_owned())
        }
        Call::WithdrawAssignment(number) => {
            store.withdraw_assignment(caller, &worksite, number, now())?;
            Ok(format!("Ticket {number} is assigned to nobody."))
        }
        Call::WriteNote(wanted) => {
            let note = WriteEntry {
                text: wanted.text,
                evidence: wanted.evidence,
                standing_rule: wanted.standing_rule,
                key: Some(key),
            };
            let written = store.write_entry(caller, floor(caller)?, &note, now())?;
            Ok(format!("Written as note {}.", written.id))
        }
        Call::SearchNotes(wanted) => {
            let search = EntrySearch {
                text: wanted.text,
                standing_rules_only: wanted.standing_rules_only,
                with_struck: wanted.with_struck,
                limit: wanted.limit,
            };
            Ok(text(&store.search_entries(
                caller,
                floor(caller)?,
                &search,
            )?))
        }
        Call::ReadNotes(numbers) => Ok(text(&store.read_entries(
            caller,
            floor(caller)?,
            &numbers,
        )?)),
        Call::StrikeNote(offered::StrikeNote { number, reason }) => {
            store.strike_entry(caller, floor(caller)?, number, &reason, now())?;
            Ok(format!("Note {number} is struck."))
        }
        Call::ReadPlan(name) => {
            let mut plan = match (name, caller) {
                (Some(name), _) => {
                    let job = operator(store, &worksite, &name)?;
                    store.plan_of(caller, &job.id)?
                }
                (None, Caller::Operator { agent, .. }) => store.plan_of(caller, agent)?,
                (None, _) => return Err(ApiError::internal("a plan of nobody")),
            };
            // What the checks took is for the person.
            for step in &mut plan.plan.steps {
                step.checks.clear();
            }
            Ok(text(&plan))
        }
        Call::FilePlan(wanted) => {
            crew.file_plan(caller, (&wanted.goals, &wanted.tickets, &wanted.steps))?;
            Ok("Filed. Step 1 is open.".to_owned())
        }
        Call::AnswerItems(answers) => {
            let answers: Vec<_> = answers
                .into_iter()
                .map(|reply| {
                    let answer = match reply.answer {
                        Reply::Fixed => ItemAnswer::Fixed,
                        Reply::Declined => ItemAnswer::Declined,
                    };
                    (reply.item, answer, reply.text)
                })
                .collect();
            crew.answer_items(caller, &answers)?;
            Ok("Noted. End the step again once every item has an answer.".to_owned())
        }
        Call::EndStep(result) => Ok(goes_on(&crew.end_step(caller, &result)?)),
        Call::ChangePlan(wanted) => Ok(goes_on(&crew.change_plan(caller, &wanted)?)),
        Call::AnswerHold(wanted) => {
            let job = operator(store, &worksite, &wanted.job)?;
            let plan = store.plan_of(caller, &job.id)?;
            let (hold, words) = (wanted.hold, wanted.text);
            let act = match wanted.answer {
                HoldReply::Continue => ActOnPlan::Continue { hold, text: words },
                HoldReply::Approve => ActOnPlan::Approve { hold, text: words },
                HoldReply::Refuse => ActOnPlan::Refuse { hold, text: words },
            };
            crew.act_on_plan(caller, plan.id, &act)?;
            Ok("Answered. The operator hears of it.".to_owned())
        }
        Call::StopPlan(wanted) => {
            let job = operator(store, &worksite, &wanted.job)?;
            let plan = store.plan_of(caller, &job.id)?;
            let stop = ActOnPlan::Stop {
                text: wanted.reason,
            };
            crew.act_on_plan(caller, plan.id, &stop)?;
            Ok("Stopped. The operator hears of it.".to_owned())
        }
    }
}

/// What an operator has to do now that its plan is where it is.
fn goes_on(plan: &Plan) -> String {
    match &plan.plan.stage {
        Stage::Working => {
            let open = plan.plan.open_step().map_or(0, |open| open + 1);
            format!("Step {open} is open.")
        }
        Stage::Checking { .. } => {
            "It is being checked. End your turn now and change no files: the result starts the next one.".to_owned()
        }
        Stage::Held { .. } => {
            "The plan is held until your foreman answers. It was told, so do not ask it as well. End your turn: the \
             answer starts the next one."
                .to_owned()
        }
        Stage::Finished => "The plan is finished, so finish its tickets.".to_owned(),
        Stage::Stopped { .. } => "The plan is over.".to_owned(),
    }
}

/// What a foreman needs to know of a job.
fn job(agent: &Agent, status: Status, plans: &[Plan]) -> Option<serde_json::Value> {
    let Person::Operator { job, .. } = &agent.person else {
        return None;
    };
    // With what goes with the state, such as the line that a dialog shows.
    let mut operator = json!(agent.state);
    operator["state"] = json!(status.as_str());
    if let Some(since) = agent.since {
        operator["for_minutes"] = json!((now() - since).max(0) / 60_000);
    }
    Some(json!({
        "job": job.name,
        "level": agent.level,
        "operator": operator,
        "holds": agent.holds,
        "working_copy": agent.copy,
        "plan": plans.iter().find(|plan| plan.operator == agent.person).map(|plan| &plan.plan.stage),
    }))
}

fn operator(store: &Store, worksite: &WorksiteKey, name: &str) -> Result<AgentRecord, ApiError> {
    let found = store.agent_named(worksite, name)?;
    match found.person {
        Person::Operator { .. } => Ok(found),
        _ => Err(ApiError::invalid(
            "that names the foreman: name one of its jobs",
        )),
    }
}

fn floor(caller: &Caller) -> Result<&FloorId, ApiError> {
    caller
        .floor()
        .ok_or_else(|| ApiError::internal("a session without a floor"))
}

fn conversation(
    store: &Store,
    caller: &Caller,
    worksite: &WorksiteKey,
    at: &Where,
) -> Result<i64, ApiError> {
    match at {
        Where::Ticket(number) => ticket_conversation(store, caller, worksite, *number),
        Where::Channel(name) => Ok(store.channel(caller, worksite, name)?),
    }
}

fn ticket_conversation(
    store: &Store,
    caller: &Caller,
    worksite: &WorksiteKey,
    number: TicketNumber,
) -> Result<i64, ApiError> {
    let found = store.ticket(caller, worksite, number)?;
    Ok(found.ticket.conversation_id)
}

fn text(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("the wire shapes write as JSON")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    #[test]
    fn a_call_that_comes_again_waits_for_the_first_and_gets_its_answer() {
        let (calls, runs) = (Calls::default(), AtomicU32::new(0));
        let call = |key: &str| {
            calls.once(key, || {
                std::thread::sleep(Duration::from_millis(30));
                let n = runs.fetch_add(1, Ordering::Relaxed);
                Ok(ToolResult {
                    text: format!("run {n}"),
                    failed: false,
                })
            })
        };
        std::thread::scope(|scope| {
            let both = [(); 2].map(|()| scope.spawn(|| call("one").expect("an answer").text));
            for answer in both {
                assert_eq!(answer.join().expect("joins"), "run 0");
            }
        });
        assert_eq!(call("two").expect("an answer").text, "run 1");
        // A failure of our own is no answer, so the next one tries again.
        let broken = calls.once("three", || Err(ApiError::internal("no")));
        assert!(broken.is_err());
        assert_eq!(call("three").expect("an answer").text, "run 2");
    }
}
