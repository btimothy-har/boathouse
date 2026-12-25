use super::fetch::start_point;
use super::locks::with_worktree_lock;
use super::remove::PATCH_FLAGS;
use super::{Context, Git, GitError, Repository, TREE_TIMEOUT, first_line};
use std::time::UNIX_EPOCH;

/// Refs under this keep the last commit of each deleted branch, after the second it was deleted in.
pub(super) const KEPT: &str = "refs/boathouse/deleted/";

/// How a branch stands against the default branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// There is no such branch any more.
    Gone,
    /// The default branch has all of its work. `tip` is the commit this was seen at.
    Landed { tip: String },
    /// It has work that is not on the default branch, or that may not be.
    Open,
}

/// How a branch stands. The default branch is fetched first.
pub fn standing(
    ctx: &Context<'_>,
    repository: &Repository,
    branch: &str,
) -> Result<Standing, GitError> {
    let default = start_point(ctx, repository)?;
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    let look = Look {
        git,
        default: &default,
    };
    look.standing(branch)
}

/// Deletes a branch that is still at `tip`, and answers with a ref that keeps that commit. git refuses to delete one
/// that is checked out anywhere, also in a folder that is not there just now.
pub fn delete_branch(
    ctx: &Context<'_>,
    repository: &Repository,
    branch: &str,
    tip: &str,
) -> Result<String, GitError> {
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    let second = ctx.now.duration_since(UNIX_EPOCH).unwrap_or_default();
    let kept = format!("{KEPT}{}/{branch}", second.as_secs());
    with_worktree_lock(&repository.main, || {
        if tip_of(&git, branch)?.as_deref() != Some(tip) {
            return Err(GitError::new(format!("the branch {branch} has moved")));
        }
        ask(&git, &["update-ref", &kept, tip])?;
        if let Err(why) = ask(&git, &["branch", "-D", "--", branch]) {
            let _ = ask(&git, &["update-ref", "-d", &kept, tip]);
            return Err(why);
        }
        Ok(kept)
    })
}

pub(super) fn ask(git: &Git<'_>, args: &[&str]) -> Result<String, GitError> {
    let out = git.timed(args, TREE_TIMEOUT);
    if out.code == 0 {
        Ok(out.stdout.trim().to_owned())
    } else {
        let why = first_line(&out.stderr);
        Err(GitError::new(format!("git {} failed: {why}", args[0])))
    }
}

pub(super) fn tip_of(git: &Git<'_>, branch: &str) -> Result<Option<String>, GitError> {
    let name = format!("refs/heads/{branch}");
    let found = ask(
        git,
        &["for-each-ref", "--format=%(refname) %(objectname)", &name],
    )?;
    // The pattern also matches what is filed under that name.
    let tip = |line: &str| {
        line.strip_prefix(&name)?
            .strip_prefix(' ')
            .map(str::to_owned)
    };
    Ok(found.lines().find_map(tip))
}

struct Look<'a> {
    git: Git<'a>,
    default: &'a str,
}

impl Look<'_> {
    fn standing(&self, branch: &str) -> Result<Standing, GitError> {
        let Some(tip) = tip_of(&self.git, branch)? else {
            return Ok(Standing::Gone);
        };
        Ok(match self.landed_as(&tip)? {
            Some(landed) if !self.was_reverted(&tip, &landed)? => Standing::Landed { tip },
            _ => Standing::Open,
        })
    }

    /// The commits with the same change on both sides, or nothing when the default branch lacks some of the work.
    fn landed_as(&self, tip: &str) -> Result<Option<Vec<String>>, GitError> {
        // Merged as it is, or commit by commit. A merge commit is never marked as the same, so one that is not on the
        // default branch leaves this open: a conflict may have been settled in it.
        let between = format!("{tip}...{}", self.default);
        let marked = self.marked(&["--left-right", &between])?;
        if !marked.iter().any(|(mark, _)| *mark == '<') {
            let own = ask(&self.git, &["rev-list", tip, &format!("^{}", self.default)])?;
            let (own, there): (Vec<_>, Vec<_>) = same(marked)
                .into_iter()
                .partition(|commit| own.lines().any(|one| one == commit));
            for commit in &own {
                if !self.is_among(commit, &there)? {
                    return Ok(None);
                }
            }
            return Ok(Some(there));
        }
        // Squashed: all of it as one commit.
        let Some(whole) = self.whole(tip)? else {
            return Ok(None);
        };
        let between = format!("{}...{}", whole.done, self.default);
        let squashed = same(self.marked(&["--right-only", &between])?);
        if !self.is_among(&whole.done, &squashed)? {
            return Ok(None);
        }
        // Its opposite came later, so somebody took it back.
        let between = format!("{}...{}", whole.undone, self.default);
        let without = format!("^{}", whole.done);
        let taken_back = same(self.marked(&["--right-only", &between, &without])?);
        Ok(taken_back.is_empty().then_some(squashed))
    }

    /// The whole change of a branch as one commit, and another that undoes it. They are on no branch, so git clears
    /// them away. There are none when the branch comes to nothing: nobody can say whether that landed.
    fn whole(&self, tip: &str) -> Result<Option<Whole>, GitError> {
        let bases = ask(&self.git, &["merge-base", "--all", tip, self.default])?;
        let [base] = bases.lines().collect::<Vec<_>>()[..] else {
            return Ok(None);
        };
        let tree = |commit: &str| ask(&self.git, &["rev-parse", &format!("{commit}^{{tree}}")]);
        let (before, after) = (tree(base)?, tree(tip)?);
        if before == after {
            return Ok(None);
        }
        let done = self.commit(&after, base)?;
        let undone = self.commit(&before, &done)?;
        Ok(Some(Whole { done, undone }))
    }

    fn commit(&self, tree: &str, parent: &str) -> Result<String, GitError> {
        let who = "Boathouse".to_owned();
        let nowhere = "boathouse@localhost".to_owned();
        let env = [
            ("GIT_AUTHOR_NAME", who.clone()),
            ("GIT_AUTHOR_EMAIL", nowhere.clone()),
            ("GIT_COMMITTER_NAME", who),
            ("GIT_COMMITTER_EMAIL", nowhere),
        ];
        let args = ["commit-tree", tree, "-p", parent, "-m", "compare"];
        let out = self.git.exec(&args, Some(TREE_TIMEOUT), &env);
        if out.code == 0 {
            Ok(out.stdout.trim().to_owned())
        } else {
            Err(GitError::new(first_line(&out.stderr)))
        }
    }

    /// Whether one of these commits makes exactly the same change. git's mark passes over differences in spaces.
    fn is_among(&self, commit: &str, others: &[String]) -> Result<bool, GitError> {
        let change = self.change(commit)?;
        for other in others {
            if self.change(other)? == change {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// What a commit changes, wherever in its files that is.
    fn change(&self, commit: &str) -> Result<String, GitError> {
        let before = format!("{commit}^");
        let mut args = vec!["diff", "--unified=0"];
        args.extend_from_slice(PATCH_FLAGS);
        args.extend_from_slice(&[&before, commit]);
        let out = self.git.timed(&args, TREE_TIMEOUT);
        if out.code != 0 {
            return Err(GitError::new(first_line(&out.stderr)));
        }
        let place = |line: &&str| line.starts_with("@@ ") || line.starts_with("index ");
        let lines = out.stdout.split_inclusive('\n');
        Ok(lines.filter(|line| !place(line)).collect())
    }

    /// Commits with git's mark: `=` has the same change on the other side, `<` and `>` are on one side only.
    fn marked(&self, args: &[&str]) -> Result<Vec<(char, String)>, GitError> {
        let mut all = vec!["rev-list", "--cherry-mark"];
        all.extend_from_slice(args);
        let found = ask(&self.git, &all)?;
        let split = |line: &str| {
            let mark = line.chars().next()?;
            Some((mark, line.get(1..)?.to_owned()))
        };
        Ok(found.lines().filter_map(split).collect())
    }

    /// Whether a commit on the default branch says that it reverts some of this. The work is not there then, and
    /// somebody may want to go on with it.
    fn was_reverted(&self, tip: &str, landed: &[String]) -> Result<bool, GitError> {
        let since = format!("{tip}..{}", self.default);
        let said = ask(
            &self.git,
            &["log", "--format=%B", "--grep=^This reverts commit ", &since],
        )?;
        for line in said.lines() {
            let Some(rest) = line.strip_prefix("This reverts commit ") else {
                continue;
            };
            let hex = |c: &char| c.is_ascii_hexdigit();
            let commit: String = rest.chars().take_while(hex).collect();
            if commit.len() < 7 {
                continue;
            }
            // The merge that brought it in has it, and that merge's first parent has not.
            let first_parent = format!("{commit}^");
            if landed.iter().any(|one| one.starts_with(&commit))
                || self.contains(tip, &commit)
                || (self.contains(&commit, tip) && !self.contains(&first_parent, tip))
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn contains(&self, commit: &str, older: &str) -> bool {
        let args = ["merge-base", "--is-ancestor", older, commit];
        self.git.timed(&args, TREE_TIMEOUT).code == 0
    }
}

struct Whole {
    done: String,
    undone: String,
}

fn same(marked: Vec<(char, String)>) -> Vec<String> {
    let same = marked.into_iter().filter(|(mark, _)| *mark == '=');
    same.map(|(_, commit)| commit).collect()
}

#[cfg(test)]
#[path = "branches_tests.rs"]
mod tests;
