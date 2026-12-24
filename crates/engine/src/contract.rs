use crate::wire::{Key, Reference};
use boathouse_domain::SessionId;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

/// What the server needs from an engine outside a running session.
pub trait Engine: Send + Sync {
    /// What people call it. Never used to decide anything.
    fn name(&self) -> &'static str;

    fn can(&self) -> Can;

    /// The version on this machine, or why it cannot be used, in words for the person who has to fix it.
    fn installed(&self) -> Result<String, EngineError>;

    /// The files its sessions read. The server unpacks them into a folder named after what they hold, so that an
    /// upgrade never changes them under a running session.
    fn files(&self) -> Vec<File>;

    /// How to start or resume a session. The host runs it.
    fn command(&self, launch: &Launch) -> Result<Command, EngineError>;

    /// What was said and done in a conversation, from where the last page stopped.
    fn transcript(&self, conversation: &Reference, from: Position) -> Result<Page, EngineError>;

    /// Asks one question outside any session and waits for an answer that fits a schema.
    fn run_once(&self, once: &Once) -> Result<Value, EngineError>;
}

/// What an engine offers. The server falls back where something is missing, instead of failing part-way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Can {
    /// A post can join a turn that is running. Otherwise it waits for the turn to end.
    pub deliver_while_busy: bool,
    /// The adapter can refuse a tool call before it runs.
    pub guards: bool,
    /// A tool call says whether a subagent made it.
    pub tell_subagents_apart: bool,
    /// What a subagent changed in a copy of its own is put back into the agent's working copy.
    pub apply_subagents_back: bool,
    /// `run_once` holds the engine to the schema. Otherwise the answer may fail to fit.
    pub structured_results: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Dockmaster,
    Skipper,
}

/// One of an engine's own files, by its path inside the folder that the server unpacks to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub path: &'static str,
    pub contents: &'static [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub session: SessionId,
    pub role: Role,
    /// Where the agent works.
    pub cwd: PathBuf,
    /// Where the engine's files were unpacked.
    pub files: PathBuf,
    /// The conversation to go on with. A new one starts without it.
    pub resume: Option<Reference>,
    /// Where the server listens, such as `http://127.0.0.1:7430`.
    pub server: String,
    pub key: Key,
}

/// What the host runs. The environment holds only what the engine and its adapter need on top of the person's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Once {
    pub prompt: String,
    /// A JSON Schema of an object.
    pub schema: Value,
    pub cwd: PathBuf,
    pub limit: Duration,
}

/// Where a page of a transcript ended. Only the engine that made it knows what it means.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Position(pub u64);

#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// Oldest first.
    pub entries: Vec<Entry>,
    /// Ask from here next time.
    pub next: Position,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Milliseconds since the epoch, when the engine recorded it.
    pub at: Option<i64>,
    #[serde(flatten)]
    pub kind: EntryKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EntryKind {
    /// What the agent was told, by a post or at its terminal.
    Told {
        text: String,
    },
    /// What the agent said.
    Said {
        text: String,
    },
    Thought {
        text: String,
    },
    Called {
        call: String,
        tool: String,
        arguments: Value,
    },
    Returned {
        call: String,
        text: String,
        failed: bool,
    },
    /// The conversation was shortened, and this stands for what came before.
    Shortened {
        summary: String,
    },
    /// The engine reported a failure.
    Failed {
        text: String,
    },
}

/// Why an engine could not do something, in words for the person or the log. It never carries what an agent wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    /// The program is missing or unusable.
    NotInstalled(String),
    /// The conversation is not where its reference says.
    NoConversation,
    TimedOut,
    Failed(String),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotInstalled(why) | Self::Failed(why) => f.write_str(why),
            Self::NoConversation => f.write_str("the engine no longer has that conversation"),
            Self::TimedOut => f.write_str("the engine did not answer in time"),
        }
    }
}

impl std::error::Error for EngineError {}
