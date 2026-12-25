//! The way to an agent's terminal: one command that does whatever is still missing.

use crate::client;
use crate::install::Place as Installed;
use boathouse_domain::{PlaceKey, SessionId};
use boathouse_host::SystemRandom;
use boathouse_host::git::{self, Context};
use boathouse_host::run::SystemRunner;
use boathouse_host::terminals::{After, TerminalError};
use boathouse_protocol::{
    AddPlace, Agent, AgentState, AgentTerminal, AgentsResponse, OpenDock, Person, PlacesResponse,
};
use serde::de::DeserializeOwned;
use std::io::{IsTerminal, stdin, stdout};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};

/// How long the server and the terminals may disagree about an agent, for example while it is being restarted.
const SETTLING: Duration = Duration::from_secs(30);
const LOOK_AGAIN: Duration = Duration::from_millis(200);

/// Talks to the Dockmaster of a folder.
pub fn dock(folder: Option<&str>) -> Result<(), String> {
    needs_a_terminal()?;
    let folder = folder.map(|given| real(Path::new(given))).transpose()?;
    let here = real(Path::new("."));
    let boathouse = Boathouse::reach()?;
    let key = match &folder {
        Some(folder) => place_key(folder)?,
        None => boathouse.place_around(&here?)?,
    };
    // Both answer with what is there when there is one.
    let place = AddPlace {
        key: key.clone(),
        label: None,
    };
    boathouse.post::<serde_json::Value>("/api/v1/places", &place)?;
    let agent: Agent = boathouse.post("/api/v1/docks", &OpenDock { place: key.clone() })?;
    let again = match folder {
        Some(_) => format!("boathouse dock {}", quoted(key.as_str())),
        None => "boathouse dock".to_owned(),
    };
    let who = format!("The Dockmaster of {}", key.folder_name());
    boathouse.talk_to(&agent, &who, &again)
}

/// Talks to the Skipper of a Boat.
pub fn boat(name: &str) -> Result<(), String> {
    needs_a_terminal()?;
    let boathouse = Boathouse::reach()?;
    let mut found = boathouse.open_boats()?;
    found.retain(|agent| boat_name(agent) == Some(name.trim()));
    if found.len() > 1
        && let Ok(here) = real(Path::new("."))
        && found.iter().any(|agent| is_at(agent, &here))
    {
        found.retain(|agent| is_at(agent, &here));
    }
    match found.as_slice() {
        [] => Err("no open Boat has that name: `boathouse boats` lists them".to_owned()),
        [agent] => {
            let who = format!("The Skipper of {}", name.trim());
            let again = format!("boathouse boat {}", quoted(name.trim()));
            boathouse.talk_to(agent, &who, &again)
        }
        several => {
            let folders: Vec<&str> = several.iter().map(|agent| agent.place.as_str()).collect();
            Err(format!(
                "several Boats have that name: run this again in the folder of one of them ({})",
                folders.join(", ")
            ))
        }
    }
}

/// Lists the open Boats of every place.
pub fn boats() -> Result<(), String> {
    let boats = Boathouse::reach()?.open_boats()?;
    if boats.is_empty() {
        println!("No Boat is open. The Dockmaster opens them: `boathouse dock`");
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

fn real(folder: &Path) -> Result<PathBuf, String> {
    match folder.canonicalize() {
        Ok(real) if real.is_dir() => Ok(real),
        _ => Err(format!(
            "there is no folder {}: name one with `boathouse dock FOLDER`",
            folder.display()
        )),
    }
}

fn place_key(folder: &Path) -> Result<PlaceKey, String> {
    if folder.parent().is_none() {
        let why = "a Dockmaster needs a folder, and not the whole disk: `boathouse dock FOLDER`";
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

    /// Puts this terminal on an agent, and on the next terminal it gets, until the person leaves. Starts the agent when
    /// it has ended before that. `again` is the command that comes back here.
    fn talk_to(&self, agent: &Agent, who: &str, again: &str) -> Result<(), String> {
        let id = match &agent.person {
            Person::Dockmaster { agent_id, .. } | Person::Skipper { agent_id, .. } => agent_id,
            Person::Human | Person::Program => return Err("that is no agent".to_owned()),
        };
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
            match (&now.agent.state, now.session) {
                (AgentState::Closed { .. }, _) => return Err(format!("{who} was closed")),
                (AgentState::Ended { why }, _) if left_behind.is_some() => {
                    println!("{who} has ended. {why}. `{again}` starts it again");
                    return Ok(());
                }
                (AgentState::Ended { why }, _) if has_restarted => {
                    return Err(format!(
                        "{who} does not start. {why}. Put that right, then run `{again}`"
                    ));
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
                        Ok(After::Left) => {
                            println!("{who} goes on. `{again}` brings you back");
                            return Ok(());
                        }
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
                    return Err(format!("{who} lost its terminal: run `{again}`"));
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
