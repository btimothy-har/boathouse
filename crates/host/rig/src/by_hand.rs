use crate::{Agent, Rig, kill, programs_in, until};
use boathouse_engine::Command;
use boathouse_fake_engine::Script;
use boathouse_fake_engine::terminal::Terminal;
use std::path::Path;
use std::time::Duration;

const READY: &[&str] = &["idle", "done"];

/// Runs a command as a person does, in a terminal of theirs. That one belongs to no core, and says so of another.
fn types(rig: &Rig, folder: &Path, args: &[&str]) -> Terminal {
    let command = Command {
        program: rig.program.display().to_string(),
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        env: vec![("HC_SESSION".to_owned(), "another".to_owned())],
    };
    let env = rig.env.iter().map(|(k, v)| (k.into(), v.into())).collect();
    Terminal::run(&command, folder, env)
}

fn shows(terminal: &mut Terminal, words: &str) {
    until(&format!("{words:?}"), || {
        let output = terminal.output();
        if output.contains(words) {
            return Some(());
        }
        assert!(
            terminal.is_running(),
            "it ended without {words:?}:\n{output}"
        );
        None
    });
}

/// Waits for the command to end, and answers with what its terminal shows.
fn ends(terminal: &mut Terminal) -> String {
    until("the end of the command", || {
        (!terminal.is_running()).then_some(())
    });
    // The last of it may still be on its way.
    std::thread::sleep(Duration::from_millis(200));
    terminal.output()
}

/// Has the agent say something by typing, and waits until it did.
fn has_it_say(terminal: &mut Terminal, agent: &Agent<'_>, words: &str) {
    agent.reaches(READY);
    // Until its own screen is drawn, keys may get lost.
    std::thread::sleep(Duration::from_secs(1));
    terminal.press(&Script::say(words).words());
    std::thread::sleep(Duration::from_millis(300));
    terminal.press("\r");
    until(&format!("the agent says {words:?}"), || {
        let said = |entry: &serde_json::Value| entry["kind"] == "said" && entry["text"] == words;
        agent.transcript().iter().any(said).then_some(())
    });
}

/// A person works from a terminal, and never needs the browser: the Dockmaster of the repository they are in, a Skipper,
/// a restart in between, an agent that ended, and a folder outside git.
pub fn by_hand(rig: &Rig) {
    let server = rig.serve();
    let inside = rig.repository.join("deep/inside");
    std::fs::create_dir_all(&inside).expect("a folder");
    let agents = || {
        let all = server.get("/api/v1/agents");
        all["agents"].as_array().expect("a list").clone()
    };

    // Nothing is open yet, and this is somewhere inside the repository.
    let mut terminal = types(rig, &inside, &["dock"]);
    let id = until("the dock", || {
        Some(agents().first()?["person"]["agent_id"].as_str()?.to_owned())
    });
    let dock = server.agent(&id);
    assert_eq!(dock.now()["place"], rig.repository.display().to_string());
    has_it_say(&mut terminal, &dock, "typed one");

    // A restart brings the person along.
    dock.act("/restart");
    has_it_say(&mut terminal, &dock, "typed two");

    // Leaving leaves the agent as it is, and coming back is the same command.
    let working = programs_in(&rig.repository);
    terminal.press("\x1c");
    let said = ends(&mut terminal);
    assert!(
        said.contains("goes on. `boathouse dock` brings you back"),
        "{said}"
    );
    assert_eq!(programs_in(&rig.repository), working);
    let mut terminal = types(rig, &rig.repository, &["dock"]);
    has_it_say(&mut terminal, &dock, "typed three");

    // It ends by itself, which is said. The same command then starts it again, in the same conversation.
    kill(&working);
    let said = ends(&mut terminal);
    assert!(said.contains("`boathouse dock` starts it again"), "{said}");
    let mut terminal = types(rig, &rig.repository, &["dock"]);
    until("it starts again", || {
        (dock.now()["state"] != "ended").then_some(())
    });
    has_it_say(&mut terminal, &dock, "typed four");
    let all = dock.transcript();
    assert!(
        all.iter().any(|entry| entry["text"] == "typed one"),
        "{all:#?}"
    );
    terminal.press("\x1c");
    ends(&mut terminal);

    let boat = server.open_boat(&rig.repository, "fix it");
    let mut terminal = types(rig, &rig.folder, &["boat", "fix it"]);
    has_it_say(&mut terminal, &boat, "typed to a skipper");
    terminal.press("\x1c");
    let said = ends(&mut terminal);
    assert!(
        said.contains("`boathouse boat 'fix it'` brings you back"),
        "{said}"
    );
    let said = ends(&mut types(rig, &rig.folder, &["boat", "gone"]));
    assert!(said.contains("`boathouse boats` lists them"), "{said}");
    let said = ends(&mut types(rig, &rig.folder, &["boats"]));
    let line = said.lines().find(|line| line.starts_with("fix it"));
    assert!(line.is_some_and(|line| line.contains("at rest")), "{said}");

    // The names are to be read, also in a list of the core's own.
    let listed = rig.command("herdr-core").args(["ls", "--json"]).output();
    let listed = String::from_utf8(listed.expect("run the core").stdout).expect("text");
    for name in ["dock-repository", "boat-fix-it"] {
        assert!(listed.contains(&format!("\"{name}\"")), "{listed}");
    }

    // No repository, and named from somewhere else.
    let plain = rig.repository.with_file_name("notes");
    std::fs::create_dir_all(&plain).expect("a folder");
    let mut terminal = types(rig, &rig.folder, &["dock", &plain.display().to_string()]);
    let id = until("the other dock", || {
        let all = agents();
        let other = all
            .iter()
            .find(|a| a["place"] == plain.display().to_string())?;
        Some(other["person"]["agent_id"].as_str()?.to_owned())
    });
    has_it_say(&mut terminal, &server.agent(&id), "typed outside git");
    shows(&mut terminal, "typed outside git");
}
