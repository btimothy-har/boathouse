//! The core's feed of changes, turned into news about sessions.

use super::wire::{Ending, Status, ours};
use super::{End, Line, OWNER, Session, State, TerminalError, Terminals};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// When the reader falls this far behind, the core notices and sends everything afresh.
const WAITING: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    /// Everything there is. It replaces all that was known.
    All(Vec<Session>),
    One(Session),
    /// Nobody can tell any more how the sessions are, until `All` comes.
    Lost,
}

/// Stops watching when dropped.
pub struct Watch {
    news: Receiver<News>,
    stop: Arc<Mutex<Stop>>,
}

#[derive(Default)]
struct Stop {
    stopped: bool,
    line: Option<UnixStream>,
}

fn lock(stop: &Mutex<Stop>) -> MutexGuard<'_, Stop> {
    stop.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Watch {
    pub(super) fn start(terminals: Terminals) -> Self {
        let (tell, news) = sync_channel(WAITING);
        let stop = Arc::new(Mutex::new(Stop::default()));
        let theirs = Arc::clone(&stop);
        thread::spawn(move || run(&terminals, &tell, &theirs));
        Self { news, stop }
    }

    /// Waits up to `limit` for the next news. `None` means there was none.
    pub fn next(&self, limit: Duration) -> Option<News> {
        match self.news.recv_timeout(limit) {
            Ok(news) => Some(news),
            Err(RecvTimeoutError::Timeout) => None,
            // The thread ends only when this is dropped, or when it panicked.
            Err(RecvTimeoutError::Disconnected) => panic!("the thread that watches has died"),
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let mut stop = lock(&self.stop);
        stop.stopped = true;
        if let Some(line) = &stop.line {
            let _ = line.shutdown(Shutdown::Both);
        }
    }
}

/// Why the thread stops for good.
struct Dropped;

fn run(terminals: &Terminals, tell: &SyncSender<News>, stop: &Mutex<Stop>) {
    let limits = terminals.limits;
    let mut pause = limits.retry;
    let mut told_lost = false;
    loop {
        let subscribed = subscribe(terminals, stop);
        if let Ok((line, snapshot)) = subscribed {
            pause = limits.retry;
            told_lost = false;
            if follow(terminals, line, snapshot, tell).is_err() {
                return;
            }
        }
        if !told_lost {
            if tell.send(News::Lost).is_err() {
                return;
            }
            told_lost = true;
        }
        thread::sleep(pause);
        pause = (pause * 2).min(limits.longest_retry);
        if lock(stop).stopped {
            return;
        }
    }
}

#[derive(Deserialize)]
struct Snapshot {
    seq: u64,
    terminals: Vec<Value>,
}

fn subscribe(terminals: &Terminals, stop: &Mutex<Stop>) -> Result<(Line, Snapshot), TerminalError> {
    let mut line = terminals.connect()?;
    {
        let mut stop = lock(stop);
        stop.line = line.reader.get_ref().try_clone().ok();
        if stop.stopped {
            return Err(TerminalError::NoAnswer);
        }
    }
    let asked = json!({ "labels": { OWNER: terminals.owner } });
    let answer = line.ask("events.subscribe", asked, terminals.limits.answer)?;
    let snapshot = serde_json::from_value(answer)
        .map_err(|_| TerminalError::Unintelligible("a feed without a start".into()))?;
    Ok((line, snapshot))
}

#[derive(Deserialize)]
struct Note {
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Deserialize)]
struct Event {
    seq: u64,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    terminal: Option<String>,
    #[serde(default)]
    data: Value,
}

#[derive(Deserialize)]
struct StatusChange {
    status: Option<Status>,
    status_ms: Option<u64>,
}

/// The sessions by their terminal's address, which is all that most events carry.
struct Table<'a> {
    owner: &'a str,
    seq: u64,
    sessions: BTreeMap<String, Session>,
}

impl Table<'_> {
    fn replace(&mut self, snapshot: Snapshot) -> News {
        self.seq = snapshot.seq;
        self.sessions = ours(snapshot.terminals, self.owner)
            .iter()
            .filter_map(|t| Some((t.address.clone(), t.session()?)))
            .collect();
        News::All(self.sessions.values().cloned().collect())
    }

    /// What an event changes. An error means that the picture can no longer be trusted.
    fn apply(&mut self, event: Event) -> Result<Option<News>, serde_json::Error> {
        if event.seq <= self.seq {
            return Ok(None);
        }
        self.seq = event.seq;
        if matches!(event.kind.as_str(), "created" | "restarted") {
            for terminal in ours(vec![event.data], self.owner) {
                if let Some(session) = terminal.session() {
                    self.sessions.insert(terminal.address, session.clone());
                    return Ok(Some(News::One(session)));
                }
            }
            return Ok(None);
        }
        let Some(address) = event.terminal else {
            return Ok(None);
        };
        let Some(session) = self.sessions.get_mut(&address) else {
            return Ok(None);
        };
        let before = session.clone();
        match event.kind.as_str() {
            "status" => {
                let change: StatusChange = serde_json::from_value(event.data)?;
                // The core clears the status of a program that has ended. That is no news.
                if !matches!(session.state, State::Gone(_)) {
                    session.state = change.status.map_or(State::Unknown, Status::into_state);
                    session.since_ms = change.status_ms;
                }
            }
            "finished" | "lost" => {
                let ending: Ending = serde_json::from_value(event.data)?;
                session.state = State::Gone(ending.how());
                session.since_ms = ending.finished_ms;
            }
            "removed" => {
                let mut session = self.sessions.remove(&address).unwrap_or(before);
                if matches!(session.state, State::Gone(_)) {
                    return Ok(None);
                }
                session.state = State::Gone(End::Lost);
                session.since_ms = None;
                return Ok(Some(News::One(session)));
            }
            _ => {}
        }
        Ok((*session != before).then(|| News::One(session.clone())))
    }
}

/// Passes changes on until the connection ends or falls silent.
fn follow(
    terminals: &Terminals,
    mut line: Line,
    snapshot: Snapshot,
    tell: &SyncSender<News>,
) -> Result<(), Dropped> {
    let mut table = Table {
        owner: &terminals.owner,
        seq: 0,
        sessions: BTreeMap::new(),
    };
    let first = table.replace(snapshot);
    tell.send(first).map_err(|_| Dropped)?;
    while let Ok(raw) = line.read_line(Instant::now() + terminals.limits.silence) {
        let Ok(note) = serde_json::from_str::<Note>(&raw) else {
            return Ok(());
        };
        let news = match note.method.as_str() {
            "missed" => serde_json::from_value(note.params).map(|all| Some(table.replace(all))),
            "event" => serde_json::from_value(note.params).and_then(|event| table.apply(event)),
            _ => Ok(None),
        };
        match news {
            Ok(Some(news)) => tell.send(news).map_err(|_| Dropped)?,
            Ok(None) => {}
            // Connecting again brings a fresh picture, which is better than one with a hole in it.
            Err(_) => return Ok(()),
        }
    }
    Ok(())
}
