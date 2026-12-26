use super::locks::with_fetch_lock;
use super::{Context, Git, GitError, NETWORK_TIMEOUT, Repository, first_line};
use crate::run::CommandOutput;

type Env<'a> = [(&'a str, String)];

/// Whether the repository has the remote that work is pushed to.
pub fn has_remote(ctx: &Context<'_>, repository: &Repository) -> Result<bool, GitError> {
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    let remote = git.run(&["remote", "get-url", "origin"]);
    match remote.code {
        0 => Ok(true),
        // git's own code for "no such remote". Any other failure is a real one.
        2 => Ok(false),
        _ => Err(failed("git remote get-url origin", &remote)),
    }
}

/// The ref that new work starts from: the remote's default branch, fetched now, or local `main` or `master` when the
/// repository has no remote called `origin`.
pub(super) fn start_point(ctx: &Context<'_>, repository: &Repository) -> Result<String, GitError> {
    with_fetch_lock(&repository.main, || {
        let git = Git {
            ctx,
            dir: &repository.main,
        };
        match has_remote(ctx, repository)? {
            true => fetched_default_branch(&git),
            false => local_default_branch(&git, repository),
        }
    })
}

/// The same, but from what was fetched last when the remote cannot be asked now.
pub(super) fn known_start_point(
    ctx: &Context<'_>,
    repository: &Repository,
) -> Result<String, GitError> {
    start_point(ctx, repository).or_else(|error| {
        let git = Git {
            ctx,
            dir: &repository.main,
        };
        let known = recorded_default_branch(&git).map(|name| format!("refs/remotes/origin/{name}"));
        known
            .filter(|name| git.run(&["show-ref", "--verify", "--quiet", name]).code == 0)
            .ok_or(error)
    })
}

fn local_default_branch(git: &Git<'_>, repository: &Repository) -> Result<String, GitError> {
    ["refs/heads/main", "refs/heads/master"]
        .into_iter()
        .find(|name| git.run(&["show-ref", "--verify", "--quiet", name]).code == 0)
        .map(str::to_owned)
        .ok_or_else(|| {
            GitError::new(format!(
                "{} has no origin and no local main or master branch to start from",
                repository.main.display()
            ))
        })
}

fn fetched_default_branch(git: &Git<'_>) -> Result<String, GitError> {
    // Nobody is there to answer a prompt, so ssh must fail instead of asking.
    let quiet = [(
        "GIT_SSH_COMMAND",
        format!("{} -o BatchMode=yes", ssh_command(git)),
    )];

    let recorded = recorded_default_branch(git);
    let mut branch = match &recorded {
        Some(branch) => branch.clone(),
        None => ask_default_branch(git, &quiet)?,
    };
    let mut fetched = fetch(git, &branch, &quiet);
    // The remote may have renamed its default branch since this clone recorded it.
    if fetched.code != 0
        && recorded.is_some()
        && fetched.stderr.contains("couldn't find remote ref")
        && let Ok(current) = ask_default_branch(git, &quiet)
        && current != branch
    {
        branch = current;
        fetched = fetch(git, &branch, &quiet);
    }
    if fetched.code != 0 {
        return Err(failed(
            &format!("git fetch origin {}", refspec(&branch)),
            &fetched,
        ));
    }
    Ok(format!("refs/remotes/origin/{branch}"))
}

fn ssh_command(git: &Git<'_>) -> String {
    if let Some(command) = git.ctx.ssh_command.as_deref()
        && !command.trim().is_empty()
    {
        return command.to_owned();
    }
    let configured = git.run(&["config", "--get", "core.sshCommand"]);
    match configured.stdout.trim() {
        command if configured.code == 0 && !command.is_empty() => command.to_owned(),
        _ => "ssh".to_owned(),
    }
}

fn recorded_default_branch(git: &Git<'_>) -> Option<String> {
    let recorded = git.run(&["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]);
    let branch = recorded.stdout.trim().strip_prefix("origin/")?;
    (recorded.code == 0 && !branch.is_empty()).then(|| branch.to_owned())
}

fn ask_default_branch(git: &Git<'_>, quiet: &Env<'_>) -> Result<String, GitError> {
    let asked = git.exec(
        &["ls-remote", "--symref", "origin", "HEAD"],
        Some(NETWORK_TIMEOUT),
        quiet,
    );
    if asked.code != 0 {
        return Err(failed("git ls-remote --symref origin HEAD", &asked));
    }
    asked
        .stdout
        .lines()
        .find_map(|line| {
            line.strip_prefix("ref: refs/heads/")?
                .strip_suffix("\tHEAD")
        })
        .filter(|branch| !branch.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| GitError::new("origin has no default branch to start from"))
}

fn refspec(branch: &str) -> String {
    format!("+refs/heads/{branch}:refs/remotes/origin/{branch}")
}

fn fetch(git: &Git<'_>, branch: &str, quiet: &Env<'_>) -> CommandOutput {
    git.exec(
        &[
            "-c",
            "gc.auto=0",
            "fetch",
            "--no-write-fetch-head",
            "--no-tags",
            "--no-recurse-submodules",
            "origin",
            &refspec(branch),
        ],
        Some(NETWORK_TIMEOUT),
        quiet,
    )
}

fn failed(command: &str, output: &CommandOutput) -> GitError {
    GitError::new(format!("{command} failed: {}", first_line(&output.stderr)))
}
