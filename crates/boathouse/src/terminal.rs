//! The way to the agents' terminals: one command that does whatever is still missing.

use crate::client;
use crate::install::Place as Installed;
use boathouse_domain::fleet::view_name;
use boathouse_domain::{AgentId, DockId, PlaceKey, SessionId};
use boathouse_host::SystemRandom;
use boathouse_host::git::{self, Checkout, Context};
use boathouse_host::run::SystemRunner;
use boathouse_host::terminals::{After, TerminalError, View, has_pressed_enter, mark_trouble};
use boathouse_protocol::{
    AddPlace, Agent, AgentState, AgentTerminal, AgentsResponse, OpenDock, Person, PlacesResponse,
};
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::io::{IsTerminal, stdin, stdout};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};

/// How long the server and the terminals may disagree about an agent, for example while it is being restarted.
const SETTLING: Duration = Duration::from_secs(30);
const LOOK_AGAIN: Duration = Duration::from_millis(200);

/// The command that a view runs. It is for this program alone, so the help leaves it out.
pub const VIEW: &str = "view";
/// How often the views below a Dockmaster's are compared with the open Boats.
const IN_STEP: Duration = Duration::from_secs(1);

/// The one way in. It opens the Dock of the current folder. In a workspace of the app the Dockmaster gets a tab there,
/// with its Skippers listed below it. Any other terminal is put on the Dockmaster, or on the Skipper of `boat`.
pub fn open(boat: Option<&str>) -> Result<(), String> {
    let here = Path::new(".").canonicalize();
    let here = here.map_err(|e| format!("this folder cannot be read: {e}"))?;
    let boathouse = Boathouse::reach()?;
    if let Some(name) = boat.map(str::trim) {
        needs_a_terminal()?;
        let skipper = boathouse.skipper(name, &here)?;
        let again = format!("boathouse open {}", quoted(name));
        return boathouse.sit_with(&skipper, &again);
    }
    let key = boathouse.place_around(&here)?;
    // Both answer with what is there when there is one.
    let place = AddPlace {
        key: key.clone(),
        label: None,
    };
    boathouse.post::<serde_json::Value>("/api/v1/places", &place)?;
    let agent: Agent = boathouse.post("/api/v1/docks", &OpenDock { place: key.clone() })?;
    let id = agent_id(&agent)?;
    if let Some(window) = boathouse.installed.window() {
        let look = Look::new()?;
        let program = look.program(id);
        let view = View {
            of: id.as_str(),
            name: &format!("view-{}", &id.as_str()[id.as_str().len() - 8..]),
            program: &program,
            cwd: Path::new(key.as_str()),
            env: &look.env,
        };
        let shown = window.show(&SystemRunner, &view, "dock");
        if shown.map_err(|why| why.to_string())? {
            return Ok(());
        }
    }
    needs_a_terminal()?;
    boathouse.sit_with(&agent, "boathouse open")
}

/// What runs in a view: this terminal shows one agent for as long as that is open, also while it has ended. The view of
/// a Dockmaster keeps those of its Skippers below it.
pub fn view(id: &str) -> Result<(), String> {
    needs_a_terminal()?;
    let id = AgentId::parse(id).map_err(|refusal| refusal.message)?;
    let mut keeps_in_step = false;
    // Opening the Dockmaster starts it. A Skipper that ended is started when somebody asks for that.
    let mut may_start = None;
    loop {
        let parted = Boathouse::reach().and_then(|boathouse| {
            let now: AgentTerminal = boathouse.get(&format!("/api/v1/agents/{id}/terminal"))?;
            if let Person::Dockmaster { dock_id, .. } = &now.agent.person
                && !keeps_in_step
            {
                keeps_in_step = true;
                let dock = dock_id.clone();
                std::thread::spawn(move || keep_in_step(&dock));
            }
            let is_dockmaster = matches!(now.agent.person, Person::Dockmaster { .. });
            boathouse.talk_to(&now.agent, may_start.unwrap_or(is_dockmaster))
        });
        match parted {
            Ok(Parted::Left | Parted::Closed) => return Ok(()),
            Ok(Parted::Ended { why }) => {
                println!("It has ended. {why}. Press Enter to start it again");
            }
            Err(why) => println!("{why}. Press Enter to try again"),
        }
        mark_trouble(true);
        may_start = Some(loop {
            if has_pressed_enter(IN_STEP) {
                break true;
            }
            if has_started(&id) {
                break false;
            }
        });
        mark_trouble(false);
    }
}

/// Whether an agent that had ended was started or closed by somebody else.
fn has_started(id: &AgentId) -> bool {
    let now = Boathouse::find().and_then(|boathouse| {
        boathouse.get::<AgentTerminal>(&format!("/api/v1/agents/{id}/terminal"))
    });
    now.is_ok_and(|now| !matches!(now.agent.state, AgentState::Ended { .. }))
}

/// Lists every open Boat of a Dock below this terminal, for as long as this program runs. The view of a Boat that is
/// closed ends by itself. While the server is away nothing changes.
fn keep_in_step(dock: &DockId) {
    let Ok(look) = Look::new() else { return };
    loop {
        if let Ok(boathouse) = Boathouse::find()
            && let Some(window) = boathouse.installed.window()
            && let Ok(mut boats) = boathouse.open_boats()
        {
            boats.retain(
                |boat| matches!(&boat.person, Person::Skipper { dock_id, .. } if dock_id == dock),
            );
            let found: Vec<_> = boats
                .iter()
                .filter_map(|boat| {
                    let id = agent_id(boat).ok()?;
                    let name = view_name(boat_name(boat)?);
                    Some((id, name, look.program(id), boat.place.as_str()))
                })
                .collect();
            let views: Vec<View<'_>> = found
                .iter()
                .map(|(id, name, program, place)| View {
                    of: id.as_str(),
                    name,
                    program,
                    cwd: Path::new(*place),
                    env: &look.env,
                })
                .collect();
            // What is missing is tried again the next time.
            let _ = window.nest(&views);
        }
        sleep(IN_STEP);
    }
}

/// How a view is started: this very program, with what it needs of this environment to find the same server and app.
struct Look {
    program: String,
    env: BTreeMap<String, String>,
}

impl Look {
    fn new() -> Result<Self, String> {
        let program = std::env::current_exe().map_err(|e| format!("find this program: {e}"))?;
        let is_wanted = |name: &str| {
            matches!(name, "PATH" | "HOME" | "BOATHOUSE_HOME") || name.starts_with("XDG_")
        };
        Ok(Self {
            program: program.display().to_string(),
            env: std::env::vars()
                .filter(|(name, _)| is_wanted(name))
                .collect(),
        })
    }

    fn program(&self, id: &AgentId) -> Vec<String> {
        vec![self.program.clone(), VIEW.to_owned(), id.to_string()]
    }
}

/// Lists the open Boats of every place.
pub fn boats() -> Result<(), String> {
    let boats = Boathouse::reach()?.open_boats()?;
    if boats.is_empty() {
        println!("No Boat is open. The Dockmaster opens them: `boathouse open`");
        return Ok(());
    }
    let rows: Vec<[String; 4]> = boats.iter().map(row).collect();
    let titles = ["BOAT", "TICKETS", "PLACE", "STATE"].map(str::to_owned);
    let width = |column: usize| {
        let cells = rows.iter().chain([&titles]);
        cells.map(|row| row[column].chars().count()).max()
    };
    let [name, tickets, place] = [0, 1, 2].map(|column| width(column).unwrap_or_default());
    for row in [&titles].into_iter().chain(&rows) {
        let [a, b, c, state] = row;
        println!("{a:name$}  {b:tickets$}  {c:place$}  {state}");
    }
    Ok(())
}

fn row(boat: &Agent) -> [String; 4] {
    let tickets: Vec<String> = boat
        .holds
        .iter()
        .map(|t| format!("#{}", t.number))
        .collect();
    let state = match &boat.state {
        AgentState::Starting => "starting".to_owned(),
        AgentState::Idle | AgentState::Done => "at rest".to_owned(),
        AgentState::Working => "working".to_owned(),
        AgentState::Blocked { .. } => "waits for you at its terminal".to_owned(),
        AgentState::Failed { line } => format!("failed: {line}"),
        AgentState::Unknown => "unknown".to_owned(),
        AgentState::Ended { why } => format!("ended: {why}"),
        AgentState::Closed { .. } => "closed".to_owned(),
    };
    [
        boat_name(boat).unwrap_or_default().to_owned(),
        tickets.join(" "),
        boat.place.folder_name().to_owned(),
        state,
    ]
}

fn boat_name(agent: &Agent) -> Option<&str> {
    match &agent.person {
        Person::Skipper { boat, .. } => Some(&boat.name),
        _ => None,
    }
}

/// Whether a folder is in the agent's place or in its working copy.
fn is_at(agent: &Agent, folder: &Path) -> bool {
    let copy = agent.copy.as_ref().map(|copy| Path::new(&copy.path));
    folder.starts_with(agent.place.as_str()) || copy.is_some_and(|copy| folder.starts_with(copy))
}

fn needs_a_terminal() -> Result<(), String> {
    if stdin().is_terminal() && stdout().is_terminal() {
        Ok(())
    } else {
        Err("this puts you at an agent's terminal, so run it in a terminal".to_owned())
    }
}

/// How a person and an agent's terminal parted.
enum Parted {
    /// The person left, and the agent goes on.
    Left,
    /// The agent is closed for good.
    Closed,
    Ended {
        why: String,
    },
}

fn agent_id(agent: &Agent) -> Result<&AgentId, String> {
    match &agent.person {
        Person::Dockmaster { agent_id, .. } | Person::Skipper { agent_id, .. } => Ok(agent_id),
        Person::Human | Person::Program => Err("that is no agent".to_owned()),
    }
}

/// What an agent is called in a sentence.
fn who(agent: &Agent) -> String {
    match boat_name(agent) {
        Some(name) => format!("The Skipper of {name}"),
        None => format!("The Dockmaster of {}", agent.place.folder_name()),
    }
}

fn place_key(folder: &Path) -> Result<PlaceKey, String> {
    if folder.parent().is_none() {
        let why = "a Dockmaster needs a folder, and not the whole disk: go to one first";
        return Err(why.to_owned());
    }
    let text = folder.to_str().ok_or("that folder's name is not text")?;
    PlaceKey::parse(text).map_err(|refusal| refusal.message)
}

/// A word as a shell takes it.
fn quoted(word: &str) -> String {
    let is_plain = |c: char| c.is_alphanumeric() || "/._-+@".contains(c);
    if !word.is_empty() && !word.starts_with('-') && word.chars().all(is_plain) {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

/// The server on this machine, which answers.
struct Boathouse {
    installed: Installed,
    address: String,
    key: String,
}

impl Boathouse {
    /// The server that runs, if one does.
    fn find() -> Result<Self, String> {
        let installed = Installed::find()?;
        Ok(Self {
            address: installed.address()?,
            key: installed.folders.read_key()?,
            installed,
        })
    }

    /// Starts the server when it is installed and does not run.
    fn reach() -> Result<Self, String> {
        let installed = Installed::find()?;
        let address = match installed.address() {
            Ok(address) => address,
            Err(_) if installed.is_installed() => {
                eprintln!("Starting Boathouse's server.");
                installed.start()?
            }
            Err(_) => {
                let why =
                    "Boathouse's server does not run and is not installed: run `boathouse install`";
                return Err(why.to_owned());
            }
        };
        let key = installed.folders.read_key()?;
        Ok(Self {
            installed,
            address,
            key,
        })
    }

    fn ask<T: DeserializeOwned>(&self, method: &str, path: &str, body: &str) -> Result<T, String> {
        let answer = client::request(&self.address, method, path, Some(&self.key), body)?;
        serde_json::from_slice(&answer)
            .map_err(|e| format!("the server is of another version ({e}): run `boathouse install`"))
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, String> {
        self.ask("GET", path, "")
    }

    fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &impl serde::Serialize,
    ) -> Result<T, String> {
        let body = serde_json::to_string(body).map_err(|e| e.to_string())?;
        self.ask("POST", path, &body)
    }

    fn open_boats(&self) -> Result<Vec<Agent>, String> {
        let mut all: AgentsResponse = self.get("/api/v1/agents")?;
        all.agents.retain(|agent| boat_name(agent).is_some());
        Ok(all.agents)
    }

    /// The place that somebody in this folder means: the nearest one in the repository, or the repository's main
    /// checkout. Outside a repository it is the folder itself.
    fn place_around(&self, here: &Path) -> Result<PlaceKey, String> {
        let context = Context {
            runner: &SystemRunner,
            random: &SystemRandom,
            now: SystemTime::now(),
            copies: PathBuf::new(),
            checkout: Checkout::default(),
            ssh_command: None,
        };
        let Ok(repository) = git::find_repository(&context, here) else {
            return place_key(here);
        };
        let known: PlacesResponse = self.get("/api/v1/places")?;
        let keys = known.places.into_iter().map(|place| place.key);
        let around = keys.filter(|key| {
            let folder = Path::new(key.as_str());
            here.starts_with(folder) && folder.starts_with(&repository.main)
        });
        match around.max_by_key(|key| key.as_str().len()) {
            Some(nearest) => Ok(nearest),
            None => place_key(&repository.main),
        }
    }

    /// The Skipper of an open Boat. When several have the name, it is the one whose folder this is.
    fn skipper(&self, name: &str, here: &Path) -> Result<Agent, String> {
        let mut found = self.open_boats()?;
        found.retain(|agent| boat_name(agent) == Some(name));
        if found.len() > 1 && found.iter().any(|agent| is_at(agent, here)) {
            found.retain(|agent| is_at(agent, here));
        }
        match found.as_slice() {
            [] => Err("no open Boat has that name: `boathouse boats` lists them".to_owned()),
            [_] => Ok(found.remove(0)),
            several => {
                let folders: Vec<&str> = several.iter().map(|a| a.place.as_str()).collect();
                Err(format!(
                    "several Boats have that name: run this again in the folder of one of them ({})",
                    folders.join(", ")
                ))
            }
        }
    }

    /// Puts the person's own terminal on an agent until they leave. `again` is the command that comes back here.
    fn sit_with(&self, agent: &Agent, again: &str) -> Result<(), String> {
        let who = who(agent);
        match self.talk_to(agent, true)? {
            Parted::Left => println!("{who} goes on. `{again}` brings you back"),
            Parted::Closed => return Err(format!("{who} was closed")),
            Parted::Ended { why } => println!("{who} has ended. {why}. `{again}` starts it again"),
        }
        Ok(())
    }

    /// Puts this terminal on an agent, and on the next terminal it gets, until the person leaves or the agent ends.
    /// `may_start` is about an agent that has ended before that.
    fn talk_to(&self, agent: &Agent, may_start: bool) -> Result<Parted, String> {
        let who = who(agent);
        let id = agent_id(agent)?;
        let path = |what: &str| format!("/api/v1/agents/{id}/{what}");
        let mut left_behind: Option<SessionId> = None;
        let mut has_restarted = false;
        let mut has_said = false;
        let mut since = Instant::now();
        loop {
            let is_settling = since.elapsed() < SETTLING;
            let now: AgentTerminal = match self.get(&path("terminal")) {
                Ok(now) => now,
                // A server that is being upgraded is back in a moment.
                Err(_) if left_behind.is_some() && is_settling => {
                    sleep(LOOK_AGAIN);
                    continue;
                }
                Err(why) => return Err(why),
            };
            match (now.agent.state, now.session) {
                (AgentState::Closed { .. }, _) => return Ok(Parted::Closed),
                (AgentState::Ended { why }, _) if has_restarted && left_behind.is_none() => {
                    return Err(format!("{who} does not start. {why}"));
                }
                (AgentState::Ended { why }, _) if left_behind.is_some() || !may_start => {
                    return Ok(Parted::Ended { why });
                }
                (AgentState::Ended { .. }, _) => {
                    self.ask::<Agent>("POST", &path("restart"), "")?;
                    has_restarted = true;
                    since = Instant::now();
                    continue;
                }
                (state, Some(session)) if left_behind.as_ref() != Some(&session) => {
                    let terminals = self.installed.terminals_at(now.socket.into());
                    match terminals.attach(&session) {
                        Ok(After::Left) => return Ok(Parted::Left),
                        Ok(After::Ended) => {
                            left_behind = Some(session);
                            since = Instant::now();
                            continue;
                        }
                        // It is known a moment before it is there, and until the server has seen that it ended.
                        Err(
                            TerminalError::NoSuchSession
                            | TerminalError::HasEnded
                            | TerminalError::NoCore
                            | TerminalError::CoreUnreachable(_),
                        ) if is_settling => {}
                        Err(why) => {
                            return Err(match state {
                                AgentState::Failed { line } => format!("{who}: {line}"),
                                _ => format!("{who}: {why}"),
                            });
                        }
                    }
                }
                (_, Some(_)) if !is_settling => {
                    return Err(format!("{who} lost its terminal"));
                }
                // It has no terminal yet. A working copy can take minutes to make.
                _ => {}
            }
            if !has_said {
                has_said = true;
                eprintln!("{who} is starting.");
            }
            sleep(LOOK_AGAIN);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_can_be_copied_as_it_is_shown() {
        for (word, shown) in [
            ("/work/my.repo", "/work/my.repo"),
            ("fix-login", "fix-login"),
            ("fix the login", "'fix the login'"),
            ("it's", r"'it'\''s'"),
            ("$HOME", "'$HOME'"),
            ("~", "'~'"),
            ("-x", "'-x'"),
        ] {
            assert_eq!(quoted(word), shown);
        }
    }

    #[test]
    fn the_whole_disk_is_no_place() {
        assert!(place_key(Path::new("/")).is_err());
        assert!(place_key(Path::new("/work")).is_ok());
    }
}
