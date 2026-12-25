//! Patch capture, stable patch identity, and tree-to-tree diffs for git working copies.

use super::{
    GitError, PATCH_FLAGS, TREE_TIMEOUT, first_line, git_exec, io_error_code, private_dir,
};
use crate::run::{CommandOutput, CommandRunner};
use crate::{Random, SystemRandom};
use boathouse_domain::printable_line;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A captured patch and its metadata.
///
/// `tree` is an unreachable loose git tree object written into the repository's object store;
/// `git gc` can prune it after its grace period, so comparing captures with [`diff_trees`] weeks
/// later can fail with [`GitError`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedPatch {
    pub base: String,
    pub tree: String,
    pub patch: Vec<u8>,
    pub patch_id: Option<String>,
    pub added: u64,
    pub deleted: u64,
}

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Result<Self, GitError> {
        let name = format!(
            "boathouse-patch-{}-{:016x}",
            std::process::id(),
            SystemRandom.bits()
        );
        let path = std::env::temp_dir().join(name);
        private_dir(&path)
            .map_err(|e| GitError::new(format!("create temp dir: {}", io_error_code(&e))))?;
        Ok(Self(path))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn git_ok(
    runner: &dyn CommandRunner,
    dir: &Path,
    args: &[&str],
    timeout: Option<Duration>,
    env: &[(&str, String)],
    stdin_file: Option<&Path>,
) -> Result<CommandOutput, GitError> {
    let out = git_exec(runner, dir, args, timeout, env, stdin_file);
    if out.code == 0 {
        return Ok(out);
    }
    let detail = first_line(&out.stderr);
    let msg = if detail.is_empty() {
        format!(
            "git {} failed (exit {})",
            args.first().copied().unwrap_or(""),
            out.code
        )
    } else {
        detail
    };
    Err(GitError::new(msg))
}

fn parse_numstat(raw: &str) -> (u64, u64) {
    let (mut added, mut deleted) = (0u64, 0u64);
    for line in raw.lines() {
        let mut cols = line.split('\t');
        if let Some(a) = cols.next().and_then(|s| s.parse::<u64>().ok()) {
            added += a;
        }
        if let Some(d) = cols.next().and_then(|s| s.parse::<u64>().ok()) {
            deleted += d;
        }
    }
    (added, deleted)
}

fn patch_id(
    runner: &dyn CommandRunner,
    worktree: &Path,
    id_patch_file: &Path,
) -> Result<Option<String>, GitError> {
    if fs::metadata(id_patch_file)
        .map(|m| m.len() == 0)
        .unwrap_or(true)
    {
        return Ok(None);
    }
    let out = git_ok(
        runner,
        worktree,
        &["patch-id", "--verbatim"],
        Some(TREE_TIMEOUT),
        &[],
        Some(id_patch_file),
    )?;
    Ok(out.stdout.split_whitespace().next().map(str::to_string))
}

fn diff_into(
    worktree: &Path,
    from: &str,
    to: &str,
    tmp: &Path,
    runner: &dyn CommandRunner,
) -> Result<CapturedPatch, GitError> {
    // Clear GIT_DIFF_OPTS so host environment cannot override context size or diff algorithm.
    let diff_env = [("GIT_DIFF_OPTS", String::new())];
    let patch_file = tmp.join("out.patch");
    let id_file = tmp.join("id.patch");

    let write_diff = |file: &Path, unified: &str| -> Result<(), GitError> {
        let out_arg = format!("--output={}", file.display());
        let mut args = vec!["-c", "core.quotepath=true", "diff"];
        args.extend_from_slice(PATCH_FLAGS);
        args.extend_from_slice(&[
            unified,
            "--inter-hunk-context=0",
            "--diff-algorithm=myers",
            "--submodule=short",
            "--ignore-submodules=none",
            "-M",
            &out_arg,
            from,
            to,
        ]);
        git_ok(runner, worktree, &args, Some(TREE_TIMEOUT), &diff_env, None)?;
        Ok(())
    };

    write_diff(&patch_file, "--unified=3")?;
    write_diff(&id_file, "--unified=0")?;

    let patch = fs::read(&patch_file)
        .map_err(|e| GitError::new(format!("read patch: {}", io_error_code(&e))))?;
    let stat = git_ok(
        runner,
        worktree,
        &[
            "diff",
            "--numstat",
            "--no-textconv",
            "--no-relative",
            "--diff-algorithm=myers",
            "--ignore-submodules=none",
            "-M",
            from,
            to,
        ],
        Some(TREE_TIMEOUT),
        &diff_env,
        None,
    )?;
    let (added, deleted) = parse_numstat(&stat.stdout);
    let patch_id = patch_id(runner, worktree, &id_file)?;

    Ok(CapturedPatch {
        base: from.to_string(),
        tree: to.to_string(),
        patch,
        patch_id,
        added,
        deleted,
    })
}

/// A repository inside the worktree, such as a submodule, with files that are not committed. `idx_env` names an index
/// that has every file of the worktree.
fn edited_inside(
    worktree: &Path,
    idx_env: &[(&str, String)],
    runner: &dyn CommandRunner,
) -> Result<Option<String>, GitError> {
    let args = [
        // Writes nothing, neither here nor in the repositories inside.
        "--no-optional-locks",
        "-c",
        "core.hooksPath=/dev/null",
        "-c",
        "core.splitIndex=false",
        "-c",
        "core.fsmonitor=false",
        "status",
        "--porcelain=v2",
        "-z",
        "--no-renames",
        "--untracked-files=normal",
        "--ignore-submodules=none",
    ];
    let status = git_ok(runner, worktree, &args, Some(TREE_TIMEOUT), idx_env, None)?.stdout;
    // `1 XY sub mH mI mW hH hI path`, where `sub` is `S<c><m><u>` for a repository: another commit, changed files, new
    // files, with a dot for each that is not so.
    Ok(status.split('\0').find_map(|entry| {
        let mut fields = entry.strip_prefix("1 ")?.splitn(8, ' ');
        let sub = fields.nth(1)?;
        (sub.starts_with('S') && sub.contains(['M', 'U']))
            .then(|| fields.nth(5).unwrap_or_default().to_owned())
    }))
}

fn write_worktree_tree(
    worktree: &Path,
    tmp_dir: &Path,
    runner: &dyn CommandRunner,
) -> Result<String, GitError> {
    let idx_rel = git_ok(
        runner,
        worktree,
        &["rev-parse", "--git-path", "index"],
        None,
        &[],
        None,
    )?
    .stdout
    .trim()
    .to_string();
    let real_index = worktree.join(idx_rel);

    let tmp_index = tmp_dir.join("index");
    if real_index.is_file() {
        fs::copy(&real_index, &tmp_index)
            .map_err(|e| GitError::new(format!("copy index: {}", io_error_code(&e))))?;
        if let Ok(mtime) = fs::metadata(&real_index).and_then(|m| m.modified())
            && let Ok(f) = fs::File::options().write(true).open(&tmp_index)
        {
            let _ = f.set_modified(mtime);
        }
    }
    let idx_env = [("GIT_INDEX_FILE", tmp_index.to_string_lossy().into_owned())];
    git_ok(
        runner,
        worktree,
        &[
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.splitIndex=false",
            "-c",
            "core.fsmonitor=false",
            "add",
            "--sparse",
            "-A",
        ],
        Some(TREE_TIMEOUT),
        &idx_env,
        None,
    )?;
    if let Some(inside) = edited_inside(worktree, &idx_env, runner)? {
        return Err(GitError::new(format!(
            "the repository in {} inside it has changes that are not committed, which no check would see: commit them \
             there first",
            printable_line(&inside)
        )));
    }
    Ok(git_ok(
        runner,
        worktree,
        &[
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.splitIndex=false",
            "-c",
            "core.fsmonitor=false",
            "write-tree",
        ],
        Some(TREE_TIMEOUT),
        &idx_env,
        None,
    )?
    .stdout
    .trim()
    .to_string())
}

/// Captures `worktree`'s working files (tracked changes and untracked non-ignored files) as an
/// unreachable git tree OID without running `git diff` or modifying `HEAD`, the real index, or
/// working files. Compare two tree OIDs for an exact files-unchanged check.
///
/// A nested git repository or submodule counts as the commit it is at, so one with changes that are
/// not committed there is an error.
pub fn capture_tree(worktree: &Path, runner: &dyn CommandRunner) -> Result<String, GitError> {
    let tmp = TempDir::new()?;
    write_worktree_tree(worktree, &tmp.0, runner)
}

/// Makes `worktree`'s files what they were when [`capture_tree`] gave `tree`. Ignored files, `HEAD`
/// and the real index stay as they are.
pub fn put_back(worktree: &Path, tree: &str, runner: &dyn CommandRunner) -> Result<(), GitError> {
    let tmp = TempDir::new()?;
    let idx_env = [(
        "GIT_INDEX_FILE",
        tmp.0.join("index").to_string_lossy().into_owned(),
    )];
    // More than once, since files may come to light when the list of ignored ones is as it was.
    for _ in 0..3 {
        if write_worktree_tree(worktree, &tmp.0, runner)? == tree {
            return Ok(());
        }
        git_ok(
            runner,
            worktree,
            &[
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "core.splitIndex=false",
                "-c",
                "core.fsmonitor=false",
                "read-tree",
                "--reset",
                "-u",
                tree,
            ],
            Some(TREE_TIMEOUT),
            &idx_env,
            None,
        )?;
    }
    Err(GitError::new(
        "the files could not be put back as they were",
    ))
}

/// The commit [`capture_patch`] measures from: the merge base of `HEAD` and `base_ref`.
pub fn base_commit(
    worktree: &Path,
    base_ref: &str,
    runner: &dyn CommandRunner,
) -> Result<String, GitError> {
    Ok(git_ok(
        runner,
        worktree,
        &["merge-base", "HEAD", base_ref],
        None,
        &[],
        None,
    )?
    .stdout
    .trim()
    .to_string())
}

/// Captures `worktree`'s working files (tracked changes and untracked non-ignored files, including
/// binaries) against the merge base of `HEAD` and `base_ref`, without modifying `HEAD`, the real
/// index, working files, stashes, or hooks.
///
/// A nested git repository or submodule is recorded only as a gitlink; its files are not included
/// in the patch. So one with changes that are not committed there is an error.
pub fn capture_patch(
    worktree: &Path,
    base_ref: &str,
    runner: &dyn CommandRunner,
) -> Result<CapturedPatch, GitError> {
    let base = base_commit(worktree, base_ref, runner)?;
    let tmp = TempDir::new()?;
    let tree = write_worktree_tree(worktree, &tmp.0, runner)?;
    diff_into(worktree, &base, &tree, &tmp.0, runner)
}

/// Diffs two tree (or commit) IDs in `worktree` using the same canonical diff and patch-id rules as
/// [`capture_patch`]. Compare two captures' `tree` fields to check whether files changed; pass
/// `(&before.tree, &after.tree)` here for a step's own change.
///
/// Fails with [`GitError`] if either tree object has been pruned by `git gc`.
pub fn diff_trees(
    worktree: &Path,
    from_tree: &str,
    to_tree: &str,
    runner: &dyn CommandRunner,
) -> Result<CapturedPatch, GitError> {
    let tmp = TempDir::new()?;
    diff_into(worktree, from_tree, to_tree, &tmp.0, runner)
}

/// Names the files that differ between two trees; a renamed file is named by both its names.
pub fn changed_paths(
    worktree: &Path,
    from_tree: &str,
    to_tree: &str,
    runner: &dyn CommandRunner,
) -> Result<Vec<String>, GitError> {
    let out = git_ok(
        runner,
        worktree,
        &[
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            "--no-relative",
            "--ignore-submodules=none",
            from_tree,
            to_tree,
        ],
        Some(TREE_TIMEOUT),
        &[],
        None,
    )?;
    Ok(out
        .stdout
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_string)
        .collect())
}

#[cfg(test)]
#[path = "patch_tests.rs"]
mod tests;
