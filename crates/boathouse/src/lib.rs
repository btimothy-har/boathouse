//! Everything the one binary does, for whichever engine it is given.

mod client;
mod install;
mod terminal;

pub use install::{UpgradeStore, upgrade_store};

use boathouse_protocol::LinkResponse;
use boathouse_server::{Folders, HOLD, MakeEngine, RECORD, Settings, kept, now, serve};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const HELP: &str = "\
Boathouse runs a crew of coding agents on your repositories.

  boathouse open [BOAT]        Talk to the Dockmaster of the repository you are in, or of this folder,
                               or to the Skipper of a Boat. Starts whatever is missing. In the app
                               that holds your terminals it opens a tab, with the Boats listed below
  boathouse boats              List the Boats
                               Ctrl+\\ leaves a Dockmaster or a Skipper, who goes on without you
  boathouse install            Put this program in place and keep its server running from login on.
                               Brings an older one up to date, and puts it back if that fails
  boathouse upgrade            Download the newest release and install it
  boathouse uninstall          Remove everything but your data. Refuses while agents run, unless
                               you add --stop-agents
  boathouse on                 Start the installed server
  boathouse off                Stop it. Agents go on
  boathouse web                Sign a browser on this machine in
  boathouse link [ADDRESS]     Print a sign-in link, for example for a phone. ADDRESS is what the
                               other device calls this server, such as https://box.example.net
  boathouse status             Say whether the server runs, and where
  boathouse restore            List the backups
  boathouse restore DAY|FILE   Put a backup in place of the store. The server has to be stopped
  boathouse serve              Run the server here until it is told to stop
  boathouse version            Say which version this is
";

/// `make_engine` is asked for the engine with the environment of the person's login shell.
#[must_use]
pub fn run(make_engine: MakeEngine) -> ExitCode {
    run_with(make_engine, upgrade_store)
}

/// The same, for tests of an upgrade that fails.
#[must_use]
pub fn run_with(make_engine: MakeEngine, upgrade_store: UpgradeStore) -> ExitCode {
    // First, because this process stands between a terminal and an engine and must do nothing else.
    let mut raw = std::env::args_os().skip(1);
    if raw.next().is_some_and(|first| first == HOLD) {
        return boathouse_host::hold::hold(&raw.collect::<Vec<_>>());
    }
    let mut raw = std::env::args_os().skip(1);
    if raw.next().is_some_and(|first| first == RECORD) {
        boathouse_host::git::record(&raw.collect::<Vec<_>>());
        return ExitCode::SUCCESS;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args.as_slice() {
        ["install"] => install::install(&make_engine, upgrade_store),
        ["upgrade"] => install::upgrade(),
        ["uninstall"] => install::uninstall(false),
        ["uninstall", "--stop-agents"] => install::uninstall(true),
        ["on"] => install::on(),
        ["off"] => install::off(),
        ["open"] => terminal::open(None),
        ["open", boat] => terminal::open(Some(boat)),
        [terminal::VIEW, agent] => terminal::view(agent),
        ["boats"] => terminal::boats(),
        ["serve"] => run_server(make_engine),
        ["web"] => web(),
        ["link"] => link(None).map(|link| println!("{link}")),
        ["link", address] => link(Some(address)).map(|link| println!("{link}")),
        ["status"] => status(),
        ["restore"] => list_backups(),
        ["restore", from] => restore(from),
        ["version" | "--version" | "-V"] => {
            println!("boathouse {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["help" | "--help" | "-h"] => {
            print!("{HELP}");
            Ok(())
        }
        _ => {
            eprint!("{HELP}");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("boathouse: {why}");
            ExitCode::FAILURE
        }
    }
}

fn run_server(make_engine: MakeEngine) -> Result<(), String> {
    let folders = Folders::from_env()?;
    let settings = Settings::read(&folders.settings_file())?;
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("start: {e}"))?
        .block_on(async {
            use tokio::signal::unix::{SignalKind, signal};
            let listen = |kind| signal(kind).map_err(|e| format!("listen for signals: {e}"));
            let mut terminate = listen(SignalKind::terminate())?;
            let mut interrupt = listen(SignalKind::interrupt())?;
            let stop = async {
                tokio::select! {
                    _ = terminate.recv() => {}
                    _ = interrupt.recv() => {}
                }
            };
            serve(&folders, &settings, make_engine, stop).await
        })
}

fn link(address: Option<&str>) -> Result<String, String> {
    if address.is_some_and(|a| !a.starts_with("https://") && !a.starts_with("http://")) {
        return Err("an address starts with https:// or http://".to_owned());
    }
    let folders = Folders::from_env()?;
    let own = folders.address()?;
    let key = folders.read_key()?;
    let body = client::request(&own, "POST", "/api/v1/sign-in-links", Some(&key), "")?;
    let link: LinkResponse =
        serde_json::from_slice(&body).map_err(|e| format!("read the server's answer: {e}"))?;
    let address = address.unwrap_or(&own).trim_end_matches('/');
    Ok(format!("{address}{}", link.path))
}

fn web() -> Result<(), String> {
    let link = link(None)?;
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let opened = Command::new(opener)
        .arg(&link)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if !opened {
        println!(
            "No browser opened. Follow this link, which works once and for ten minutes:\n{link}"
        );
    }
    Ok(())
}

fn status() -> Result<(), String> {
    let address = Folders::from_env()?.address()?;
    client::request(&address, "GET", "/api/v1/health", None, "")?;
    println!("running at {address}");
    Ok(())
}

fn list_backups() -> Result<(), String> {
    let folder = Folders::from_env()?.backups();
    let found = kept(&folder);
    if found.is_empty() {
        return Err(format!("there are no backups in {}", folder.display()));
    }
    for backup in found {
        println!("{}", backup.day);
    }
    Ok(())
}

fn restore(from: &str) -> Result<(), String> {
    let folders = Folders::from_env()?;
    let _running = folders.lock()?;
    let backup: PathBuf = kept(&folders.backups())
        .into_iter()
        .find(|kept| kept.day == from)
        .map_or_else(|| Path::new(from).to_owned(), |kept| kept.path);
    if !backup.is_file() {
        return Err(format!(
            "there is no backup {}: `boathouse restore` lists them",
            backup.display()
        ));
    }
    let done =
        boathouse_store::restore(&backup, &folders.database(), now()).map_err(|e| e.to_string())?;
    println!(
        "Restored {}. Sign in again after starting the server.",
        backup.display()
    );
    if let Some(replaced) = done.replaced {
        println!("The store it replaced is kept as {}", replaced.display());
    }
    Ok(())
}
