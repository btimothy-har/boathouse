use super::fetch::start_point;
use super::locks::with_worktree_lock;
use super::{
    Context, Git, GitError, Repository, TREE_TIMEOUT, first_line, io_error_code, private_dir, real,
};
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Branches that Boathouse makes start with this, so that nobody mistakes one for the person's.
const BRANCH_PREFIX: &str = "boat/";

/// A boat's own checkout of the whole repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingCopy {
    pub path: PathBuf,
    pub branch: String,
    /// The full ref that the branch was cut from.
    pub base: String,
    /// The folder inside the copy that matches the dock's folder inside the repository.
    pub subfolder: Option<String>,
}

/// Makes a working copy of `repository` for work in `folder`, which is the repository or a folder inside it.
///
/// It is cut from the default branch as the remote has it now, or from local `main` or `master` when there is no
/// remote. A copy that cannot be finished leaves no folder and no worktree behind.
pub fn make_copy(
    ctx: &Context<'_>,
    repository: &Repository,
    folder: &Path,
) -> Result<WorkingCopy, GitError> {
    let base = start_point(ctx, repository)?;
    let root = ctx.folder_for(repository);
    private_dir(&root).map_err(|e| cannot_create(&root, &e))?;
    let (path, branch) = claim_folder(ctx, repository, &root)?;
    let path_arg = path.to_string_lossy();
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    let added = with_worktree_lock(&repository.main, || {
        let added = git.timed(
            &[
                "worktree",
                "add",
                "--no-track",
                "-b",
                &branch,
                &path_arg,
                &base,
            ],
            TREE_TIMEOUT,
        );
        if added.code != 0 {
            git.timed(&["worktree", "remove", "--force", &path_arg], TREE_TIMEOUT);
        }
        added
    });
    if added.code != 0 {
        let _ = fs::remove_dir_all(&path);
        return Err(GitError::new(format!(
            "git worktree add {} failed: {}",
            path.display(),
            first_line(&added.stderr)
        )));
    }
    // A folder that exists only in the person's checkout is not in the copy.
    let subfolder =
        subfolder_of(&repository.main, folder).filter(|folder| path.join(folder).is_dir());
    Ok(WorkingCopy {
        path: real(&path),
        branch,
        base,
        subfolder,
    })
}

/// The path of `target` inside `root`, or `None` when it is `root` itself or lies outside it.
pub fn subfolder_of(root: &Path, target: &Path) -> Option<String> {
    let inside = real(target).strip_prefix(real(root)).ok()?.to_path_buf();
    let mut parts = Vec::new();
    for component in inside.components() {
        let Component::Normal(part) = component else {
            return None;
        };
        parts.push(part.to_string_lossy().into_owned());
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Takes a folder name that no copy, saved patch or branch has. Creating the folder is what claims the name, so two
/// copies made at once cannot get the same one.
fn claim_folder(
    ctx: &Context<'_>,
    repository: &Repository,
    root: &Path,
) -> Result<(PathBuf, String), GitError> {
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    let time = utc_stamp(ctx.now);
    loop {
        let name = format!("{time}-{:016x}", ctx.random.bits());
        if root.join(format!("{name}.patch")).exists() {
            continue;
        }
        let path = root.join(&name);
        match fs::create_dir(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(cannot_create(&path, &e)),
        }
        let branch = format!("{BRANCH_PREFIX}{name}");
        let reference = format!("refs/heads/{branch}");
        if git
            .run(&["show-ref", "--verify", "--quiet", &reference])
            .code
            == 0
        {
            let _ = fs::remove_dir(&path);
            continue;
        }
        return Ok((path, branch));
    }
}

fn cannot_create(path: &Path, error: &std::io::Error) -> GitError {
    GitError::new(format!(
        "cannot create the working copy folder {}: {}",
        path.display(),
        io_error_code(error)
    ))
}

/// The time as `20261224-210533`, in UTC so that names sort by age whatever the machine's time zone does.
fn utc_stamp(now: SystemTime) -> String {
    let seconds = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let (days, time) = (seconds / 86_400, seconds % 86_400);
    // Counts years from March, so that a leap day is the last day of its year (Howard Hinnant's civil_from_days).
    let shifted = days + 719_468;
    let (era, day_of_era) = (shifted / 146_097, shifted % 146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = era * 400 + year_of_era + u64::from(month <= 2);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        time / 3600,
        time / 60 % 60,
        time % 60
    )
}

#[cfg(test)]
#[path = "copy_tests.rs"]
mod tests;
