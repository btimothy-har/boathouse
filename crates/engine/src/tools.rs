//! The tools an agent gets from Hopper: their names, their words, and how a call is read. What a call does is the
//! server's business, and an adapter only passes both along.

mod offered;

pub use offered::of;

use crate::Role;
use crate::wire::{Tool, ToolCall};
use hopper_domain::fleet::JobLevel;
use hopper_domain::plans::{Change, ItemId, NewStep};
use hopper_domain::tickets::{TicketNumber, TicketState};
use hopper_protocol::{ActOnTicket, EditTicket};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// A call that names a tool of this role and fits it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    ListTickets(ListTickets),
    ReadTicket(TicketNumber),
    FileTicket(FileTicket),
    EditTicket(TicketNumber, EditTicket),
    ActOnTicket(TicketNumber, ActOnTicket),
    ReadPosts(ReadPosts),
    Post(Post),
    Ask(Ask),
    ListJobs,
    ReadScreen(String),
    OpenJob(OpenJob),
    RestartJob(String),
    CloseJob(String),
    AssignTicket(AssignTicket),
    WithdrawAssignment(TicketNumber),
    WriteNote(WriteNote),
    SearchNotes(SearchNotes),
    ReadNotes(Vec<i64>),
    StrikeNote(StrikeNote),
    /// Of the job that is named, or the operator's own.
    ReadPlan(Option<String>),
    FilePlan(FilePlan),
    AnswerItems(Vec<ItemReply>),
    EndStep(String),
    ChangePlan(Change),
    AnswerHold(AnswerHold),
    StopPlan(StopPlan),
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenJob {
    pub job: String,
    pub level: Option<JobLevel>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilePlan {
    pub goals: Vec<String>,
    pub tickets: Vec<TicketNumber>,
    pub steps: Vec<NewStep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemReply {
    pub item: ItemId,
    pub answer: Reply,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    Fixed,
    Declined,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnswerHold {
    pub job: String,
    pub hold: u32,
    pub answer: HoldReply,
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoldReply {
    Continue,
    Approve,
    Refuse,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StopPlan {
    pub job: String,
    pub reason: String,
}

/// Jobs are named here and never numbered, because their names are what agents read in posts.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssignTicket {
    pub number: TicketNumber,
    pub job: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WriteNote {
    pub text: String,
    #[serde(default)]
    pub evidence: Option<String>,
    #[serde(default)]
    pub standing_rule: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct SearchNotes {
    pub text: Option<String>,
    pub standing_rules_only: bool,
    pub with_struck: bool,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StrikeNote {
    pub number: i64,
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ListTickets {
    /// Without any, every state but closed.
    pub states: Vec<TicketState>,
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileTicket {
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub parent: Option<TicketNumber>,
    #[serde(default)]
    pub waits_for: Vec<TicketNumber>,
    #[serde(default)]
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Where {
    Ticket(TicketNumber),
    Channel(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadPosts {
    /// Posts for this agent that it has not taken yet.
    New,
    /// The newest page of a conversation, or the page before a post.
    In { at: Where, before: Option<i64> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Post {
    pub at: Where,
    pub text: String,
    /// Jobs by name, or the foreman by that word.
    pub mentions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// Without one, a foreman asks in the channel that every worksite has, and an operator in the ticket it holds.
    pub at: Option<Where>,
    pub text: String,
}

/// Reads a call as this role may make it. The error is for the agent that made the call.
pub fn read(role: Role, call: &ToolCall) -> Result<Call, String> {
    let known = of(role).into_iter().find(|tool| tool.name == call.name);
    let Some(tool) = known else {
        return Err("Hopper has no such tool for you.".to_owned());
    };
    if call.by_subagent && !tool.for_subagents {
        return Err(format!(
            "Only the main agent may use {}. Give it your result and let it decide.",
            tool.name
        ));
    }
    let arguments = without_blanks(&tool, call.arguments.clone());
    match tool.name.as_str() {
        LIST_TICKETS => fits(arguments).map(Call::ListTickets),
        READ_TICKET => numbered::<Nothing>(arguments).map(|(number, _)| Call::ReadTicket(number)),
        FILE_TICKET => fits(arguments).map(Call::FileTicket),
        EDIT_TICKET => numbered(arguments).map(|(number, edit)| Call::EditTicket(number, edit)),
        ACT_ON_TICKET => numbered(arguments).map(|(number, act)| Call::ActOnTicket(number, act)),
        READ_POSTS => {
            let raw: RawRead = fits(arguments)?;
            match (raw.ticket, raw.channel, raw.before) {
                // The posts are the main agent's, and reading them here would hide them from it.
                (None, None, None) if call.by_subagent => {
                    Err("name the ticket or channel to read".to_owned())
                }
                (None, None, None) => Ok(Call::ReadPosts(ReadPosts::New)),
                (ticket, channel, before) => {
                    let at = worksite_of(ticket, channel)?;
                    Ok(Call::ReadPosts(ReadPosts::In { at, before }))
                }
            }
        }
        POST => {
            let raw: RawPost = fits(arguments)?;
            let at = worksite_of(raw.ticket, raw.channel)?;
            Ok(Call::Post(Post {
                at,
                text: raw.text,
                mentions: raw.mentions,
            }))
        }
        ASK_PERSON | ASK_FOREMAN => {
            let raw: RawAsk = fits(arguments)?;
            let at = match (raw.ticket, raw.channel) {
                (None, None) => None,
                (ticket, channel) => Some(worksite_of(ticket, channel)?),
            };
            Ok(Call::Ask(Ask { at, text: raw.text }))
        }
        LIST_JOBS => fits::<Nothing>(arguments).map(|_| Call::ListJobs),
        READ_SCREEN => fits(arguments).map(|OneJob { job }| Call::ReadScreen(job)),
        OPEN_JOB => fits(arguments).map(Call::OpenJob),
        RESTART_JOB => fits(arguments).map(|OneJob { job }| Call::RestartJob(job)),
        CLOSE_JOB => fits(arguments).map(|OneJob { job }| Call::CloseJob(job)),
        ASSIGN_TICKET => fits(arguments).map(Call::AssignTicket),
        WITHDRAW_ASSIGNMENT => {
            numbered::<Nothing>(arguments).map(|(number, _)| Call::WithdrawAssignment(number))
        }
        WRITE_NOTE => fits(arguments).map(Call::WriteNote),
        SEARCH_NOTES => fits(arguments).map(Call::SearchNotes),
        READ_NOTES => fits(arguments).map(|Notes { numbers }| Call::ReadNotes(numbers)),
        STRIKE_NOTE => fits(arguments).map(Call::StrikeNote),
        READ_PLAN if role == Role::Operator => {
            fits::<Nothing>(arguments).map(|_| Call::ReadPlan(None))
        }
        READ_PLAN => fits(arguments).map(|OneJob { job }| Call::ReadPlan(Some(job))),
        FILE_PLAN => fits(arguments).map(Call::FilePlan),
        ANSWER_ITEMS => fits(arguments).map(|Replies { answers }| Call::AnswerItems(answers)),
        END_STEP => fits(arguments).map(|StepResult { result }| Call::EndStep(result)),
        CHANGE_PLAN => fits(arguments).map(Call::ChangePlan),
        ANSWER_HOLD => fits(arguments).map(Call::AnswerHold),
        STOP_PLAN => fits(arguments).map(Call::StopPlan),
        _ => unreachable!("every tool in the list is read above"),
    }
    .map_err(|why: String| format!("{} was not called: {why}", tool.name))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRead {
    ticket: Option<TicketNumber>,
    channel: Option<String>,
    before: Option<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPost {
    ticket: Option<TicketNumber>,
    channel: Option<String>,
    text: String,
    #[serde(default)]
    mentions: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAsk {
    ticket: Option<TicketNumber>,
    channel: Option<String>,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OneJob {
    job: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Notes {
    numbers: Vec<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replies {
    answers: Vec<ItemReply>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StepResult {
    result: String,
}

/// Takes out the blank fields that a call does not need. Models fill in what they mean to leave out, and airport
/// refused their calls for it (its issue 17). An edit keeps them: there they empty a text, or take a ticket from its
/// parent.
fn without_blanks(tool: &Tool, mut arguments: Value) -> Value {
    let is_needed = |name: &str| {
        let needed = tool.parameters["required"].as_array();
        needed.is_some_and(|all| all.iter().any(|one| one == name))
    };
    let is_blank = |value: &Value| match value {
        Value::Null => true,
        Value::String(text) => text.trim().is_empty(),
        _ => false,
    };
    if tool.name != EDIT_TICKET
        && let Some(fields) = arguments.as_object_mut()
    {
        fields.retain(|name, value| is_needed(name) || !is_blank(value));
    }
    arguments
}

fn fits<T: DeserializeOwned>(arguments: Value) -> Result<T, String> {
    serde_json::from_value(arguments).map_err(|error| error.to_string())
}

/// Takes `number` out, so that what is left can be a shape that refuses fields it does not know.
fn numbered<T: DeserializeOwned>(mut arguments: Value) -> Result<(TicketNumber, T), String> {
    let number = arguments
        .as_object_mut()
        .and_then(|fields| fields.remove("number"))
        .ok_or("it needs the ticket's number")?;
    Ok((fits(number)?, fits(arguments)?))
}

fn worksite_of(ticket: Option<TicketNumber>, channel: Option<String>) -> Result<Where, String> {
    match (ticket, channel) {
        (Some(ticket), None) => Ok(Where::Ticket(ticket)),
        (None, Some(channel)) => Ok(Where::Channel(channel)),
        _ => Err("name one conversation: either a ticket or a channel".to_owned()),
    }
}

const LIST_TICKETS: &str = "list_tickets";
const READ_TICKET: &str = "read_ticket";
const FILE_TICKET: &str = "file_ticket";
const EDIT_TICKET: &str = "edit_ticket";
const ACT_ON_TICKET: &str = "act_on_ticket";
const READ_POSTS: &str = "read_posts";
const POST: &str = "post";
const ASK_PERSON: &str = "ask_person";
const ASK_FOREMAN: &str = "ask_foreman";
const LIST_JOBS: &str = "list_jobs";
const READ_SCREEN: &str = "read_screen";
const OPEN_JOB: &str = "open_job";
const RESTART_JOB: &str = "restart_job";
const CLOSE_JOB: &str = "close_job";
const ASSIGN_TICKET: &str = "assign_ticket";
const WITHDRAW_ASSIGNMENT: &str = "withdraw_assignment";
const WRITE_NOTE: &str = "write_note";
const SEARCH_NOTES: &str = "search_notes";
const READ_NOTES: &str = "read_notes";
const STRIKE_NOTE: &str = "strike_note";
const READ_PLAN: &str = "read_plan";
const FILE_PLAN: &str = "file_plan";
const ANSWER_ITEMS: &str = "answer_items";
const END_STEP: &str = "end_step";
const CHANGE_PLAN: &str = "change_plan";
const ANSWER_HOLD: &str = "answer_hold";
const STOP_PLAN: &str = "stop_plan";

#[cfg(test)]
mod tests {
    use super::*;
    use hopper_domain::tickets::CloseReason;
    use serde_json::json;

    const ROLES: [Role; 2] = [Role::Foreman, Role::Operator];

    fn call(name: &str, arguments: Value) -> ToolCall {
        ToolCall {
            call: "c1".into(),
            name: name.into(),
            arguments,
            by_subagent: false,
        }
    }

    /// Something that fits a property's schema.
    fn sample(schema: &Value) -> Value {
        if let Some(words) = schema["enum"].as_array() {
            return words[0].clone();
        }
        if let Some(examples) = schema["examples"].as_array() {
            return examples[0].clone();
        }
        match schema["type"].as_str() {
            Some("integer") | None => json!(3),
            Some("string") => json!("words"),
            Some("boolean") => json!(true),
            Some("array") => json!([sample(&schema["items"])]),
            Some("object") => {
                let fields = schema["properties"].as_object().expect("properties");
                let all = fields
                    .iter()
                    .map(|(name, field)| (name.clone(), sample(field)));
                Value::Object(all.collect())
            }
            Some(other) => panic!("no sample for {other}"),
        }
    }

    #[test]
    fn every_schema_describes_what_is_read() {
        for role in ROLES {
            for tool in of(role) {
                let fields = tool.parameters["properties"]
                    .as_object()
                    .expect("properties");
                let needed: Vec<&str> = tool.parameters["required"]
                    .as_array()
                    .expect("required")
                    .iter()
                    .map(|name| name.as_str().expect("a name"))
                    .collect();
                let mut base = json!({});
                for name in &needed {
                    base[*name] = sample(&fields[*name]);
                }
                // Either of the two names a conversation, and neither is needed by itself.
                if tool.name == POST && role == Role::Foreman {
                    base["ticket"] = json!(1);
                }
                read(role, &call(&tool.name, base.clone())).expect(&tool.name);
                for (name, schema) in fields {
                    let mut with = base.clone();
                    with[name.as_str()] = sample(schema);
                    if name == "channel" {
                        with.as_object_mut().expect("fields").remove("ticket");
                    }
                    if name == "before" {
                        with["ticket"] = json!(1);
                    }
                    read(role, &call(&tool.name, with)).unwrap_or_else(|e| panic!("{name}: {e}"));
                }
                for name in needed {
                    let mut without = base.clone();
                    without.as_object_mut().expect("fields").remove(name);
                    assert!(
                        read(role, &call(&tool.name, without)).is_err(),
                        "{} {name}",
                        tool.name
                    );
                }
            }
        }
    }

    #[test]
    fn every_action_in_the_schema_is_one() {
        for role in ROLES {
            let act = of(role)
                .into_iter()
                .find(|t| t.name == ACT_ON_TICKET)
                .expect("act");
            for action in act.parameters["properties"]["action"]["enum"]
                .as_array()
                .expect("enum")
            {
                let arguments = json!({"number": 1, "action": action, "rank": 1, "reason": CloseReason::ALL[0].as_str()});
                read(role, &call(ACT_ON_TICKET, arguments)).expect("an action");
            }
        }
    }

    #[test]
    fn a_call_that_does_not_fit_says_what_to_do() {
        let refused = |name: &str, arguments: Value| {
            read(Role::Operator, &call(name, arguments)).expect_err("refused")
        };
        assert_eq!(refused("rm", json!({})), "Hopper has no such tool for you.");
        assert!(refused(READ_TICKET, json!({})).contains("the ticket's number"));
        assert!(refused(POST, json!({"text": "hi"})).contains("either a ticket or a channel"));
        for tool in [
            LIST_JOBS,
            OPEN_JOB,
            ASSIGN_TICKET,
            WRITE_NOTE,
            ANSWER_HOLD,
            STOP_PLAN,
        ] {
            assert!(refused(tool, json!({})).contains("no such tool"), "{tool}");
        }
        let both = json!({"text": "hi", "ticket": 1, "channel": "general"});
        assert!(refused(ASK_FOREMAN, both).contains("either a ticket or a channel"));
        assert!(refused(ASK_PERSON, json!({"text": "hi"})).contains("no such tool"));
        assert!(refused(LIST_TICKETS, json!({"worksite": "/x"})).contains("unknown field"));
        // The person looks for questions in channels alone, so a foreman is offered nothing else.
        let ask = of(Role::Foreman).into_iter().find(|t| t.name == ASK_PERSON);
        let fields = ask.expect("the tool").parameters["properties"].clone();
        assert_eq!(fields["ticket"], Value::Null);
        assert_eq!(fields["channel"]["type"], "string");
    }

    /// Models fill in what they mean to leave out.
    #[test]
    fn a_blank_field_that_is_not_needed_counts_as_left_out() {
        for role in ROLES {
            for tool in of(role) {
                let fields = tool.parameters["properties"].as_object().expect("fields");
                let needed = tool.parameters["required"].as_array().expect("needed");
                let mut base = json!({});
                for name in needed.iter().filter_map(Value::as_str) {
                    base[name] = sample(&fields[name]);
                }
                if tool.name == POST {
                    base["ticket"] = json!(1);
                }
                let without = read(role, &call(&tool.name, base.clone())).expect(&tool.name);
                for (name, schema) in fields {
                    // An edit names what it changes, and a text can be emptied.
                    if !base[name.as_str()].is_null() || tool.name == EDIT_TICKET {
                        continue;
                    }
                    let blanks = match schema["type"].as_str() {
                        Some("string") => vec![json!(""), json!("  "), Value::Null],
                        _ => vec![Value::Null],
                    };
                    for blank in blanks {
                        let mut with = base.clone();
                        with[name.as_str()] = blank;
                        let with = read(role, &call(&tool.name, with));
                        assert_eq!(with.as_ref(), Ok(&without), "{} {name}", tool.name);
                    }
                }
            }
        }
        let emptied = json!({"number": 1, "body": ""});
        let Ok(Call::EditTicket(_, edit)) = read(Role::Foreman, &call(EDIT_TICKET, emptied)) else {
            panic!("an edit");
        };
        assert_eq!(edit.body.as_deref(), Some(""));
        let needed = json!({"number": 1, "text": null});
        assert!(read(Role::Operator, &call(POST, needed)).is_err());
    }

    #[test]
    fn a_subagent_reads_and_never_writes() {
        for tool in of(Role::Foreman) {
            let reads = ["list_", "read_", "search_"]
                .iter()
                .any(|verb| tool.name.starts_with(verb));
            assert_eq!(tool.for_subagents, reads, "{}", tool.name);
        }
        let mut post = call(POST, json!({"ticket": 1, "text": "hi"}));
        post.by_subagent = true;
        assert!(
            read(Role::Operator, &post)
                .expect_err("refused")
                .contains("Only the main agent")
        );
        let mut mine = call(READ_POSTS, json!({}));
        assert_eq!(
            read(Role::Operator, &mine),
            Ok(Call::ReadPosts(ReadPosts::New))
        );
        mine.by_subagent = true;
        assert!(read(Role::Operator, &mine).is_err());
    }
}
