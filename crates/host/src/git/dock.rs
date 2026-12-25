//! The Dockmaster's own checkout: a worktree on no branch, at the default branch. It is named after its dock, so that a
//! dock finds it again.

use super::copy::place_inside;
use super::fetch::{known_start_point, start_point};
use super::find::is_in_repository;
use super::locks::with_worktree_lock;
use super::remove::is_linked_worktree;
use super::{
    Context, Git, GitError, Removed, Repository, TREE_TIMEOUT, WorkingCopy, find_repository,
    first_line, private_dir, remove_copy,
};
use boathouse_domain::DockId;
use boathouse_domain::fleet::{LeftBehind, Unsaved};
use std::path::{Path, PathBuf};

fn name(dock: &DockId) -> String {
    format!("dock-{dock}")
}

/// The folder a dock over `place` works in: its own checkout, or the folder in it that matches the place. It is made
/// when it is not there. Outside git it is the place itself.
pub fn dock_folder(ctx: &Context<'_>, place: &Path, dock: &DockId) -> Result<PathBuf, GitError> {
    if !is_in_repository(ctx, place)? {
        return Ok(place.to_owned());
    }
    let repository = find_repository(ctx, place)?;
    let root = ctx.folder_for(&repository);
    let path = root.join(name(dock));
    if !path.exists() {
        private_dir(&root)
            .map_err(|e| GitError::new(format!("cannot create {}: {e}", root.display())))?;
        check_out(ctx, &repository, &path)?;
    } else if !is_linked_worktree(ctx, &repository, &path).map_err(GitError::new)? {
        return Err(GitError::new(format!(
            "{} is in the way: it is no checkout of this repository. Move it somewhere else",
            path.display()
        )));
    }
    // A folder that exists only in the person's checkout is not in this one.
    let inside = place_inside(ctx, place).map(|folder| path.join(folder));
    Ok(inside.filter(|folder| folder.is_dir()).unwrap_or(path))
}

fn check_out(ctx: &Context<'_>, repository: &Repository, path: &Path) -> Result<(), GitError> {
    let base = known_start_point(ctx, repository)?;
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    let to = path.to_string_lossy();
    // By force, since git still knows a checkout whose folder somebody deleted.
    let args = ["worktree", "add", "--force", "--detach", &to, &base];
    let added = with_worktree_lock(&repository.main, || git.timed(&args, TREE_TIMEOUT));
    if added.code == 0 {
        return Ok(());
    }
    Err(GitError::new(format!(
        "git worktree add {to} failed: {}",
        first_line(&added.stderr)
    )))
}

/// Moves a dock's checkout to the default branch as the remote has it now. One that would lose something stays as it is,
/// and the answer says why. `may_move` is asked last, since fetching can take a while.
pub fn refresh_dock_folder(
    ctx: &Context<'_>,
    place: &Path,
    dock: &DockId,
    may_move: &dyn Fn() -> bool,
) -> Result<Option<LeftBehind>, GitError> {
    if !is_in_repository(ctx, place)? {
        return Ok(None);
    }
    let repository = find_repository(ctx, place)?;
    let path = ctx.folder_for(&repository).join(name(dock));
    if !is_linked_worktree(ctx, &repository, &path).map_err(GitError::new)? {
        return Ok(None);
    }
    let newest = start_point(ctx, &repository)?;
    let git = Git { ctx, dir: &path };
    let ask = |args: &[&str]| {
        let out = git.timed(args, TREE_TIMEOUT);
        match out.code {
            0 => Ok(out.stdout.trim().to_owned()),
            _ => Err(GitError::new(format!(
                "git {} failed: {}",
                args[0],
                first_line(&out.stderr)
            ))),
        }
    };
    let count = |range: String| {
        let said = ask(&["rev-list", "--count", &range])?;
        said.parse::<u32>()
            .map_err(|e| GitError::new(e.to_string()))
    };
    let by = count(format!("HEAD..{newest}"))?;
    if by == 0 {
        return Ok(None);
    }
    let left = |because| Ok(Some(LeftBehind { by, because }));
    if !ask(&["status", "--porcelain"])?.is_empty() {
        return left(Unsaved::Changes);
    }
    if count(format!("{newest}..HEAD"))? > 0 {
        return left(Unsaved::Commits);
    }
    if !may_move() {
        return Err(GitError::new("somebody works in it"));
    }
    // git itself refuses to write over a change, and with this over an ignored file too.
    ask(&[
        "checkout",
        "--quiet",
        "--no-overwrite-ignore",
        "--detach",
        &newest,
    ])?;
    Ok(None)
}

/// Removes a dock's own checkout as [`remove_copy`] does, so nothing in it is lost. `None` when it has none.
pub fn remove_dock_folder(ctx: &Context<'_>, place: &Path, dock: &DockId) -> Option<Removed> {
    let repository = find_repository(ctx, place).ok()?;
    let path = ctx.folder_for(&repository).join(name(dock));
    let copy = WorkingCopy {
        // Commits that nothing else holds get a branch whose name starts with this.
        branch: format!("boat/{}", name(dock)),
        base: String::new(),
        subfolder: None,
        path,
    };
    copy.path
        .exists()
        .then(|| remove_copy(ctx, &repository, &copy))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_support::*;
    use std::fs;

    fn dock() -> DockId {
        DockId::mint(7)
    }

    #[test]
    fn a_dock_has_one_checkout_of_the_default_branch_for_all_its_life() {
        let s = Scratch::new("dock");
        let ctx = s.ctx(&SandboxRunner);
        // The person is in the middle of something else.
        run_git(&s.main_dir, &["checkout", "-q", "-b", "theirs"]);
        commit_file(&s.main_dir, "a.txt", "theirs");
        fs::write(s.main_dir.join("open.txt"), "open").unwrap();
        let pushed = commit_file(&s.peer, "b.txt", "two");
        run_git(&s.peer, &["push", "-q", "origin", "main"]);

        let place = s.main_dir.join("areas/team-a");
        let folder = dock_folder(&ctx, &place, &dock()).unwrap();
        assert!(folder.ends_with(format!("dock-{}/areas/team-a", dock())));
        assert_eq!(run_git(&folder, &["rev-parse", "HEAD"]), pushed);
        assert_ne!(git_exit(&folder, &["symbolic-ref", "-q", "HEAD"]), 0);
        let status = run_git(&s.main_dir, &["status", "--porcelain"]);
        assert_eq!(status.trim(), "?? open.txt");

        fs::write(folder.join("mine.txt"), "mine").unwrap();
        assert_eq!(dock_folder(&ctx, &place, &dock()).unwrap(), folder);
        assert!(folder.join("mine.txt").exists());
        let other = dock_folder(&ctx, &place, &DockId::mint(8)).unwrap();
        assert_ne!(other, folder);

        let top = folder.ancestors().nth(2).unwrap().to_owned();
        fs::remove_dir_all(&top).unwrap();
        assert_eq!(dock_folder(&ctx, &place, &dock()).unwrap(), folder);
        assert!(!folder.join("mine.txt").exists());
    }

    #[test]
    fn a_checkout_follows_the_default_branch_and_loses_nothing() {
        let s = Scratch::new("dock-moves");
        let ctx = s.ctx(&SandboxRunner);
        let folder = dock_folder(&ctx, &s.main_dir, &dock()).unwrap();
        let theirs = run_git(&s.main_dir, &["rev-parse", "HEAD"]);
        let head = || run_git(&folder, &["rev-parse", "HEAD"]);
        let push = |file: &str| {
            let commit = commit_file(&s.peer, file, "new");
            run_git(&s.peer, &["push", "-q", "origin", "main"]);
            commit
        };
        let refresh = |may: bool| refresh_dock_folder(&ctx, &s.main_dir, &dock(), &|| may);
        let left = |by, because| Ok(Some(LeftBehind { by, because }));

        assert_eq!(refresh(true), Ok(None));
        let first = push("one.txt");
        assert!(refresh(false).is_err());
        assert_ne!(head(), first);
        assert_eq!(refresh(true), Ok(None));
        assert_eq!(head(), first);

        let second = push("two.txt");
        fs::write(folder.join("open.txt"), "open").unwrap();
        assert_eq!(refresh(true), left(1, Unsaved::Changes));
        assert_eq!(head(), first);
        fs::remove_file(folder.join("open.txt")).unwrap();
        let own = commit_file(&folder, "own.txt", "own");
        assert_eq!(refresh(true), left(1, Unsaved::Commits));
        assert_eq!(head(), own);
        run_git(&folder, &["checkout", "-q", &first]);
        assert_eq!(refresh(true), Ok(None));
        assert_eq!(head(), second);

        // A file that git was told to ignore, and that somebody else committed.
        let exclude = run_git(&folder, &["rev-parse", "--git-path", "info/exclude"]);
        let exclude = folder.join(exclude.trim());
        fs::create_dir_all(exclude.parent().unwrap()).unwrap();
        fs::write(exclude, "notes.txt\n").unwrap();
        fs::write(folder.join("notes.txt"), "mine").unwrap();
        push("notes.txt");
        assert!(refresh(true).is_err());
        assert_eq!(
            fs::read_to_string(folder.join("notes.txt")).unwrap(),
            "mine"
        );
        assert_eq!(run_git(&s.main_dir, &["rev-parse", "HEAD"]), theirs);
    }

    #[test]
    fn a_removed_checkout_loses_neither_changes_nor_commits() {
        let s = Scratch::new("dock-gone");
        let ctx = s.ctx(&SandboxRunner);
        assert_eq!(remove_dock_folder(&ctx, &s.main_dir, &dock()), None);
        let folder = dock_folder(&ctx, &s.main_dir, &dock()).unwrap();
        let commit = commit_file(&folder, "c.txt", "kept");
        fs::write(folder.join("open.txt"), "open").unwrap();
        let removed = remove_dock_folder(&ctx, &s.main_dir, &dock()).unwrap();
        assert!(!removed.kept && !folder.exists(), "{}", removed.line);
        let patch = fs::read_to_string(removed.patch_path.unwrap()).unwrap();
        assert!(patch.contains("open.txt"));
        let holds = run_git(&s.main_dir, &["branch", "--contains", &commit]);
        assert!(holds.contains("boat/dock-"), "{holds}");
    }

    #[test]
    fn without_its_remote_a_dock_starts_from_what_was_fetched_last() {
        let s = Scratch::new("dock-away");
        let ctx = s.ctx(&SandboxRunner);
        let known = run_git(&s.main_dir, &["rev-parse", "refs/remotes/origin/main"]);
        fs::rename(&s.origin, s.root.join("away")).unwrap();
        let folder = dock_folder(&ctx, &s.main_dir, &dock()).unwrap();
        assert_eq!(run_git(&folder, &["rev-parse", "HEAD"]), known);
    }

    #[test]
    fn outside_git_a_dock_works_in_its_place() {
        let s = Scratch::new("dock-plain");
        let ctx = s.ctx(&SandboxRunner);
        let plain = s.root.join("plain");
        fs::create_dir(&plain).unwrap();
        assert_eq!(dock_folder(&ctx, &plain, &dock()).unwrap(), plain);
        assert_eq!(remove_dock_folder(&ctx, &plain, &dock()), None);
        assert!(plain.is_dir());
    }

    #[test]
    fn a_folder_of_somebody_elses_under_that_name_is_left_alone() {
        let s = Scratch::new("dock-taken");
        let ctx = s.ctx(&SandboxRunner);
        let folder = dock_folder(&ctx, &s.main_dir, &DockId::mint(8)).unwrap();
        let taken = folder.with_file_name(name(&dock()));
        fs::create_dir_all(&taken).unwrap();
        fs::write(taken.join("x"), "x").unwrap();
        let refused = dock_folder(&ctx, &s.main_dir, &dock()).unwrap_err();
        assert!(refused.message.contains("is in the way"), "{refused}");
        assert!(taken.join("x").exists());
    }
}
