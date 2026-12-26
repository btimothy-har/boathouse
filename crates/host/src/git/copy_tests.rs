use super::*;
use crate::Random;
use crate::git::NETWORK_TIMEOUT;
use crate::git::test_support::*;
use crate::git::{Checkout, has_remote, remove_copy};
use crate::run::{CommandRunner, RunOptions};
use std::collections::HashSet;
use std::os::unix::fs::PermissionsExt;
use std::sync::Barrier;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

#[test]
fn copies_are_filed_by_label_inside_the_copies_folder() {
    let s = Scratch::new("sub");
    assert_eq!(
        subfolder_of(&s.main_dir, &s.main_dir.join("areas/team-a")),
        Some("areas/team-a".into())
    );
    assert_eq!(subfolder_of(&s.main_dir, &s.main_dir), None);
    assert_eq!(subfolder_of(&s.main_dir, &s.root.join("other")), None);
    let ctx = s.ctx(&SandboxRunner);
    for (label, folder) in [("..My Repo/Name!!", "My-Repo-Name-"), ("...", "repository")] {
        let copy = make_copy(&ctx, &s.repository(label), &s.main_dir, None).unwrap();
        assert_eq!(copy.path.parent(), Some(s.copies.join(folder).as_path()));
    }
}

#[test]
fn full_copy_fetches_origin_tip_preserves_ssh_command_and_handles_nested_subfolder() {
    let s = Scratch::new("plain");
    let pushed = commit_file(&s.peer, "b.txt", "two");
    run_git(&s.peer, &["push", "-q", "origin", "main"]);
    run_git(
        &s.main_dir,
        &["config", "core.sshCommand", "ssh -i /custom/key"],
    );
    let runner = Intercept::new(|_, _, _| None);
    let copy = s.make(&runner, &s.main_dir.join("areas/team-a")).unwrap();
    assert_eq!(copy.base, "refs/remotes/origin/main");
    assert_eq!(copy.subfolder.as_deref(), Some("areas/team-a"));
    assert_eq!(
        run_git(&copy.path, &["symbolic-ref", "--short", "HEAD"]),
        copy.branch
    );
    assert_eq!(run_git(&copy.path, &["rev-parse", "HEAD"]), pushed);
    assert_ne!(
        git_exit(
            &copy.path,
            &["config", "--get", &format!("branch.{}.remote", copy.branch)]
        ),
        0
    );
    assert_ne!(
        git_exit(
            &copy.path,
            &["config", "--get", &format!("branch.{}.merge", copy.branch)]
        ),
        0
    );
    let calls = runner.calls.lock().unwrap();
    assert!(calls.iter().any(|(p, a, e, t)| {
        p == "git"
            && a.contains(&"fetch".into())
            && *t == Some(NETWORK_TIMEOUT)
            && e.iter()
                .any(|(k, v)| k == "GIT_SSH_COMMAND" && v == "ssh -i /custom/key -o BatchMode=yes")
            && e.iter().any(|(k, v)| k == "LC_ALL" && v == "C")
    }));

    let untracked_sub = s.main_dir.join("areas/only-local");
    fs::create_dir_all(&untracked_sub).unwrap();
    assert_eq!(
        s.make(&SandboxRunner, &untracked_sub).unwrap().subfolder,
        None
    );
}

#[test]
fn a_repository_with_an_origin_has_a_remote_and_a_broken_answer_is_no_no() {
    let s = Scratch::new("remote");
    let repository = s.repository("r");
    let git = Intercept::new(|_, _, _| None);
    assert_eq!(has_remote(&s.ctx(&git), &repository), Ok(true));
    let broken = Intercept::new(|_, _, _| Some(cmd_out(128, "", "fatal: bad config\n")));
    assert!(has_remote(&s.ctx(&broken), &repository).is_err());
    run_git(&s.main_dir, &["remote", "remove", "origin"]);
    assert_eq!(has_remote(&s.ctx(&git), &repository), Ok(false));
}

#[test]
fn start_point_handles_ls_remote_errors_hook_cleanup_and_local_fallbacks() {
    let s = Scratch::new("startpt");
    run_git(&s.main_dir, &["remote", "set-head", "origin", "-d"]);
    let ls_trace = Intercept::new(|_, _, _| None);
    assert_eq!(
        s.make(&ls_trace, &s.main_dir).unwrap().base,
        "refs/remotes/origin/main"
    );
    assert!(ls_trace.calls.lock().unwrap().iter().any(|(p, a, e, t)| {
        p == "git"
            && a.contains(&"ls-remote".into())
            && *t == Some(NETWORK_TIMEOUT)
            && e.iter()
                .any(|(k, v)| k == "GIT_SSH_COMMAND" && v.contains("-o BatchMode=yes"))
    }));

    let fail_ls = Intercept::new(|p, a, _| {
        (p == "git" && a.contains(&"ls-remote"))
            .then(|| cmd_out(128, "", "warning: noise\nfatal: auth refused\n"))
    });
    assert!(
        s.make(&fail_ls, &s.main_dir)
            .unwrap_err()
            .message
            .ends_with("git ls-remote --symref origin HEAD failed: fatal: auth refused")
    );

    let empty_ls = Intercept::new(|p, a, _| {
        (p == "git" && a.contains(&"ls-remote")).then(|| cmd_out(0, "deadbeef\tHEAD\n", ""))
    });
    assert_eq!(
        s.make(&empty_ls, &s.main_dir).unwrap_err().message,
        "origin has no default branch to start from"
    );

    let fail_fetch = Intercept::new(|p, a, _| {
        (p == "git" && a.contains(&"fetch"))
            .then(|| cmd_out(128, "", "warning: retrying\nfatal: remote down\n"))
    });
    assert!(s.make(&fail_fetch, &s.main_dir).unwrap_err().message.contains("git fetch origin +refs/heads/main:refs/remotes/origin/main failed: fatal: remote down"));

    // Real failing post-checkout hook leaves no folder and no worktree registration.
    let hooks = s.root.join("fail-hooks");
    fs::create_dir_all(&hooks).unwrap();
    let hook = hooks.join("post-checkout");
    fs::write(&hook, "#!/bin/sh\necho 'fatal: hook boom' >&2\nexit 1\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    run_git(
        &s.main_dir,
        &["config", "core.hooksPath", hooks.to_str().unwrap()],
    );
    let wt_before = fs::read_dir(s.copies.join("alpha")).unwrap().count();
    let err = s.make(&SandboxRunner, &s.main_dir).unwrap_err();
    assert!(err.message.contains("git worktree add") && err.message.contains("fatal: hook boom"));
    assert_eq!(
        fs::read_dir(s.copies.join("alpha")).unwrap().count(),
        wt_before
    );
    let wt_count = run_git(&s.main_dir, &["worktree", "list", "--porcelain"])
        .lines()
        .filter(|l| l.starts_with("worktree "))
        .count();
    assert_eq!(wt_count, wt_before + 1);
    let branches = run_git(&s.main_dir, &["branch", "--list", "job/*"]);
    assert_eq!(branches.lines().count(), wt_before);
    run_git(&s.main_dir, &["config", "--unset", "core.hooksPath"]);

    run_git(&s.main_dir, &["remote", "remove", "origin"]);
    assert_eq!(
        s.make(&SandboxRunner, &s.main_dir).unwrap().base,
        "refs/heads/main"
    );
    run_git(&s.main_dir, &["branch", "-m", "main", "master"]);
    assert_eq!(
        s.make(&SandboxRunner, &s.main_dir).unwrap().base,
        "refs/heads/master"
    );
    run_git(&s.main_dir, &["branch", "-m", "master", "trunk"]);
    assert!(
        s.make(&SandboxRunner, &s.main_dir)
            .unwrap_err()
            .message
            .contains("has no origin and no local main or master branch")
    );
}

#[test]
fn atomic_claim_resampling_and_non_eexist_failure_match_rules() {
    let s = Scratch::new("conc");
    let ts = "20261208-144223";
    let dir = s.copies.join("alpha");
    fs::create_dir_all(&dir).unwrap();

    struct Race<'a>(&'a Barrier, Dealt, AtomicBool);
    impl Random for Race<'_> {
        fn bits(&self) -> u64 {
            if self.2.swap(false, Ordering::SeqCst) {
                self.0.wait();
            }
            self.1.bits()
        }
    }
    let shared = 0xaaaa;
    let barrier = Barrier::new(2);
    let (s_r, b_r) = (&s, &barrier);
    let pair: Vec<WorkingCopy> = thread::scope(|scope| {
        let handles: Vec<_> = [0xbbbb, 0xcccc]
            .into_iter()
            .map(|fb| {
                scope.spawn(move || {
                    let u = Race(b_r, Dealt::new(&[shared, fb]), AtomicBool::new(true));
                    make_copy(
                        &s_r.ctx_with(&SandboxRunner, &u),
                        &s_r.repository("alpha"),
                        &s_r.main_dir,
                        None,
                    )
                    .unwrap()
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_ne!(pair[0].path, pair[1].path);
    assert!(
        pair.iter()
            .any(|c| c.path == dir.join(format!("{ts}-{shared:016x}")))
    );
    for c in &pair {
        assert_eq!(
            run_git(&c.path, &["symbolic-ref", "--short", "HEAD"]),
            c.branch
        );
    }

    let ids: [u64; 4] = [1, 2, 3, 4];
    fs::create_dir(dir.join(format!("{ts}-{:016x}", ids[0]))).unwrap();
    fs::write(dir.join(format!("{ts}-{:016x}.patch", ids[1])), "x").unwrap();
    run_git(
        &s.main_dir,
        &["branch", &format!("job/{ts}-{:016x}", ids[2])],
    );
    let numbers = Dealt::new(&ids);
    let copy = make_copy(
        &s.ctx_with(&SandboxRunner, &numbers),
        &s.repository("alpha"),
        &s.main_dir,
        None,
    )
    .unwrap();
    assert_eq!(copy.path, dir.join(format!("{ts}-{:016x}", ids[3])));
    assert!(dir.join(format!("{ts}-{:016x}", ids[0])).is_dir());
    assert_eq!(
        fs::read_to_string(dir.join(format!("{ts}-{:016x}.patch", ids[1]))).unwrap(),
        "x"
    );
    assert_eq!(
        git_exit(
            &s.main_dir,
            &[
                "show-ref",
                "--verify",
                "--quiet",
                &format!("refs/heads/job/{ts}-{:016x}", ids[2])
            ]
        ),
        0
    );
    assert!(!dir.join(format!("{ts}-{:016x}", ids[2])).exists());

    // Non-AlreadyExists claim error returns immediately with OS error code (EACCES).
    // Root ignores the folder's mode, so there is nothing to see when the tests run as root.
    if !is_root() {
        let ro_dir = s.copies.join("read-only");
        fs::create_dir_all(&ro_dir).unwrap();
        fs::set_permissions(&ro_dir, fs::Permissions::from_mode(0o500)).unwrap();
        let u = Dealt::new(&[5]);
        let err = make_copy(
            &s.ctx_with(&SandboxRunner, &u),
            &s.repository("read-only"),
            &s.main_dir,
            None,
        )
        .unwrap_err();
        fs::set_permissions(&ro_dir, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(
            err.message
                .contains("cannot create the working copy folder")
                && err.message.ends_with(": EACCES")
        );
    }
}

fn is_root() -> bool {
    let id = SandboxRunner.run("id", &["-u"], RunOptions::default());
    id.stdout.trim() == "0"
}

#[test]
fn seven_copies_at_once_each_get_their_own_folder_and_branch() {
    let s = Scratch::new("seven");
    let copies: Vec<WorkingCopy> = thread::scope(|scope| {
        let handles: Vec<_> = (0..7)
            .map(|_| scope.spawn(|| s.make(&SandboxRunner, &s.main_dir)))
            .collect();
        handles
            .into_iter()
            .map(|h| {
                h.join()
                    .unwrap()
                    .expect("a copy made at the same time as others")
            })
            .collect()
    });
    let paths: HashSet<_> = copies.iter().map(|c| &c.path).collect();
    let branches: HashSet<_> = copies.iter().map(|c| &c.branch).collect();
    assert_eq!((paths.len(), branches.len()), (7, 7));
    for copy in &copies {
        let head = run_git(&copy.path, &["symbolic-ref", "--short", "HEAD"]);
        assert_eq!(head, copy.branch);
    }
}

#[test]
fn a_renamed_default_branch_is_found_again() {
    let s = Scratch::new("renamed");
    run_git(&s.peer, &["push", "-q", "origin", "main:trunk"]);
    run_git(&s.origin, &["symbolic-ref", "HEAD", "refs/heads/trunk"]);
    run_git(&s.origin, &["branch", "-D", "main"]);
    let copy = s.make(&SandboxRunner, &s.main_dir).unwrap();
    assert_eq!(copy.base, "refs/remotes/origin/trunk");
}

#[test]
fn stamps_are_utc_dates() {
    for (seconds, stamp) in [
        (0, "19700101-000000"),
        (951_782_399, "20000228-235959"),
        (951_782_400, "20000229-000000"),
        (951_868_800, "20000301-000000"),
        (1_796_740_943, "20261208-144223"),
        (1_798_761_599, "20261231-235959"),
        (1_798_761_600, "20270101-000000"),
        (4_107_542_400, "21000301-000000"),
    ] {
        assert_eq!(
            utc_stamp(UNIX_EPOCH + std::time::Duration::from_secs(seconds)),
            stamp
        );
    }
}

fn folders(s: &Scratch) -> usize {
    fs::read_dir(s.copies.join("alpha")).unwrap().count()
}

fn worktrees(s: &Scratch) -> usize {
    let list = run_git(&s.main_dir, &["worktree", "list", "--porcelain"]);
    list.lines().filter(|l| l.starts_with("worktree ")).count()
}

fn branches(s: &Scratch) -> String {
    run_git(&s.main_dir, &["branch", "--list", "job/*"])
}

fn make_with(s: &Scratch, command: &str, limit: Duration) -> Result<WorkingCopy, GitError> {
    let env = [("FROM_THE_SHELL".to_owned(), "yes".to_owned())];
    let setup = Setup { command, env: &env };
    make_copy_within(
        &s.ctx(&SandboxRunner),
        &s.repository("alpha"),
        &s.main_dir.join("areas/team-a"),
        Some(setup),
        limit,
    )
}

#[test]
fn a_setup_command_runs_in_the_copy_before_its_branch_exists() {
    let s = Scratch::new("setup");
    let command = concat!(
        r#"git show-ref --quiet "refs/heads/$HOPPER_BRANCH" && touch early; "#,
        r#"printf '%s|' "$PWD" "$HOPPER_COPY" "$HOPPER_WORK_DIR" "$HOPPER_BRANCH" "#,
        r#""$HOPPER_MAIN" "$FROM_THE_SHELL" > seen"#
    );
    let copy = make_with(&s, command, Duration::from_secs(20)).unwrap();
    assert!(!copy.path.join("early").exists());
    let seen = fs::read_to_string(copy.path.join("seen")).unwrap();
    let path = copy.path.display();
    let main = s.main_dir.display();
    let branch = &copy.branch;
    assert_eq!(
        seen,
        format!("{path}|{path}|{path}/areas/team-a|{branch}|{main}|yes|")
    );
    assert_eq!(
        run_git(&copy.path, &["symbolic-ref", "--short", "HEAD"]),
        copy.branch
    );
}

#[test]
fn a_setup_command_that_fails_leaves_nothing_behind() {
    let s = Scratch::new("setup-fails");
    let command = "touch made; echo first >&2; printf 'no \\033[31mpackages\\n\\n' >&2; exit 3";
    let error = make_with(&s, command, Duration::from_secs(20)).unwrap_err();
    let start = "the repository's set-up command failed (exit 3): no ";
    assert!(error.message.starts_with(start), "{error}");
    assert!(error.message.ends_with("packages"), "{error}");
    assert!(!error.message.contains('\u{1b}'));
    let error = make_with(&s, "echo out; exit 1", Duration::from_secs(20)).unwrap_err();
    assert!(error.message.ends_with("(exit 1): out"), "{error}");
    let error = make_with(&s, "sleep 30", Duration::from_millis(200)).unwrap_err();
    assert!(error.message.ends_with("timed out after 200 ms"), "{error}");
    assert_eq!((folders(&s), worktrees(&s)), (0, 1));
    assert_eq!(branches(&s), "");
}

#[test]
fn a_branch_that_the_setup_command_made_is_kept() {
    let s = Scratch::new("setup-branch");
    let command = r#"git update-ref "refs/heads/$HOPPER_BRANCH" HEAD"#;
    let error = make_with(&s, command, Duration::from_secs(20)).unwrap_err();
    assert!(
        error.message.starts_with("cannot start the branch job/"),
        "{error}"
    );
    assert_eq!((folders(&s), worktrees(&s)), (0, 1));
    assert!(branches(&s).starts_with("job/"));
}

#[test]
fn a_copy_goes_where_the_person_wants_it_with_the_files_they_named() {
    let s = Scratch::new("copy-set");
    let worksite = s.main_dir.join("areas/team-a");
    let mut ctx = s.ctx(&SandboxRunner);
    ctx.checkout = Checkout {
        folder: Some(s.root.join("elsewhere")),
        only: Some(vec!["tools".into()]),
    };
    let copy = make_copy(&ctx, &s.repository("alpha"), &worksite, None).unwrap();
    assert_eq!(copy.path.parent().unwrap(), s.root.join("elsewhere"));
    assert_eq!(copy.subfolder.as_deref(), Some("areas/team-a"));
    let has = |file: &str| copy.path.join(file).exists();
    assert!(has("a.txt") && has("areas/team-a/a.txt") && has("tools/meta/cfg.yml"));
    assert!(!has("areas/team-b"));
    assert_eq!(run_git(&copy.path, &["status", "--porcelain"]), "");
    // Nobody else's checkout loses a file.
    assert!(s.main_dir.join("areas/team-b/b.txt").exists());
    assert_eq!(run_git(&s.main_dir, &["status", "--porcelain"]), "");
    let whole = s.make(&SandboxRunner, &s.main_dir).unwrap();
    assert!(whole.path.join("areas/team-b/b.txt").exists());

    // What is written outside those folders is saved too, and the patch is where all the others are.
    commit_file(&copy.path, "areas/team-a/a.txt", "mine");
    fs::create_dir(copy.path.join("areas/team-b")).unwrap();
    fs::write(copy.path.join("areas/team-b/new.txt"), "new").unwrap();
    let removed = remove_copy(&ctx, &s.repository("alpha"), &copy);
    assert!(!removed.kept, "{}", removed.line);
    let patch = removed.patch_path.unwrap();
    assert_eq!(patch.parent().unwrap(), s.copies.join("alpha"));
    let patch = fs::read_to_string(patch).unwrap();
    assert!(
        patch.contains("team-b/new.txt") && !patch.contains("deleted file"),
        "{patch}"
    );
}

#[test]
fn a_part_of_a_repository_that_cannot_be_checked_out_leaves_nothing_behind() {
    let s = Scratch::new("copy-part");
    let fails = Intercept::new(|_, args: &[&str], _: &RunOptions<'_>| {
        args.contains(&"sparse-checkout")
            .then(|| cmd_out(128, "", "fatal: no room"))
    });
    let mut ctx = s.ctx(&fails);
    ctx.checkout.only = Some(Vec::new());
    let err = make_copy(&ctx, &s.repository("alpha"), &s.main_dir, None).unwrap_err();
    assert!(err.message.contains("fatal: no room"), "{err}");
    assert_eq!(fs::read_dir(s.copies.join("alpha")).unwrap().count(), 0);
    let list = run_git(&s.main_dir, &["worktree", "list"]);
    assert_eq!(list.lines().count(), 1, "{list}");
}
