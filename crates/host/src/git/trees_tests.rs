use super::*;
use crate::git::test_support::{SandboxRunner, commit_file, run_git as git_ok};
use crate::run::{CommandOutput, RunOptions};
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;

struct Repo {
    root: TempDir,
    main: PathBuf,
    base: String,
}

impl Repo {
    fn new() -> Self {
        let root = TempDir::new().unwrap();
        let main = root.0.join("main");
        fs::create_dir(&main).unwrap();
        git_ok(&main, &["init", "-b", "main"]);
        fs::write(main.join(".gitignore"), "*.log\nbuild/\n").unwrap();
        let app: String = (1..=10).map(|i| format!("line{i}\n")).collect();
        fs::write(main.join("app.txt"), app).unwrap();
        fs::write(main.join("delete-me.txt"), "gone\n").unwrap();
        fs::write(
            main.join("rename-me.txt"),
            "alpha\nbeta\ngamma\ndelta\nepsilon\nzeta\n",
        )
        .unwrap();
        fs::write(main.join("run.sh"), "#!/bin/sh\necho hi\n").unwrap();
        fs::write(main.join("latin1.txt"), b"hello\n").unwrap();
        git_ok(&main, &["add", "-A"]);
        git_ok(&main, &["commit", "-q", "-m", "base"]);
        let base = git_ok(&main, &["rev-parse", "HEAD"]);
        Self { root, main, base }
    }

    fn linked_worktree(&self, branch: &str) -> PathBuf {
        let wt = self.root.0.join(format!("wt-{branch}"));
        git_ok(
            &self.main,
            &[
                "worktree",
                "add",
                "-b",
                branch,
                wt.to_str().unwrap(),
                "HEAD",
            ],
        );
        wt
    }
}

fn snapshot_tree(dir: &Path, exclude: &[&str]) -> BTreeMap<String, (Vec<u8>, bool)> {
    let mut map = BTreeMap::new();
    fn walk(
        base: &Path,
        cur: &Path,
        exclude: &[&str],
        out: &mut BTreeMap<String, (Vec<u8>, bool)>,
    ) {
        for entry in fs::read_dir(cur).unwrap() {
            let path = entry.unwrap().path();
            let rel = path
                .strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if rel == ".git"
                || exclude
                    .iter()
                    .any(|e| rel == *e || rel.starts_with(&format!("{e}/")))
            {
                continue;
            }
            let meta = fs::symlink_metadata(&path).unwrap();
            if meta.is_dir() {
                walk(base, &path, exclude, out);
            } else {
                let exec = meta.permissions().mode() & 0o111 != 0;
                out.insert(rel, (fs::read(&path).unwrap(), exec));
            }
        }
    }
    walk(dir, dir, exclude, &mut map);
    map
}

#[derive(PartialEq, Eq, Debug)]
struct WorktreeSnapshot {
    head: String,
    branch: String,
    status: String,
    stash: String,
    index: Vec<u8>,
    git_dir_entries: Vec<String>,
    files: BTreeMap<String, (Vec<u8>, bool)>,
}

fn snapshot_worktree(wt: &Path) -> WorktreeSnapshot {
    let git_dir = wt.join(git_ok(wt, &["rev-parse", "--git-dir"]));
    let idx = wt.join(git_ok(wt, &["rev-parse", "--git-path", "index"]));
    let mut entries: Vec<String> = fs::read_dir(&git_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    entries.sort();
    WorktreeSnapshot {
        head: git_ok(wt, &["rev-parse", "HEAD"]),
        branch: git_ok(wt, &["symbolic-ref", "-q", "HEAD"]),
        status: git_ok(wt, &["--no-optional-locks", "status", "--porcelain"]),
        stash: git_ok(wt, &["stash", "list"]),
        index: fs::read(&idx).unwrap(),
        git_dir_entries: entries,
        files: snapshot_tree(wt, &[]),
    }
}

fn apply_all_change_kinds(wt: &Path) {
    let app = "changed1\nline2\nline3\nline4\nline5\nline6\nline7\nline8\nline9\nchanged10\n";
    fs::write(wt.join("app.txt"), app).unwrap();
    fs::remove_file(wt.join("delete-me.txt")).unwrap();
    fs::rename(wt.join("rename-me.txt"), wt.join("renamed.txt")).unwrap();
    fs::write(
        wt.join("renamed.txt"),
        "alpha\nbeta\ngamma\ndelta\nepsilon\nzeta-edited\n",
    )
    .unwrap();
    fs::set_permissions(wt.join("run.sh"), fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(wt.join("new.txt"), "new-a\nnew-b\n").unwrap();
    fs::write(wt.join("empty.txt"), b"").unwrap();
    fs::write(wt.join("logo.bin"), b"\x00\x01\x02\xffbinary\x00").unwrap();
    fs::write(wt.join("latin1.txt"), b"caf\xe9\n").unwrap();
    fs::write(wt.join("debug.log"), "ignored\n").unwrap();
    fs::create_dir_all(wt.join("build")).unwrap();
    fs::write(wt.join("build/out.o"), b"\x7fELF").unwrap();
}

struct EnvRunner(&'static str, &'static str);
impl CommandRunner for EnvRunner {
    fn run(&self, program: &str, args: &[&str], options: RunOptions<'_>) -> CommandOutput {
        let mut env = vec![(self.0, self.1.to_string())];
        env.extend_from_slice(options.env);
        SandboxRunner.run(
            program,
            args,
            RunOptions {
                env: &env,
                ..options
            },
        )
    }
}

#[test]
fn a_capture_holds_every_file_and_changes_nothing_whatever_the_settings() {
    for (linked, hostile) in [(false, false), (true, false), (false, true), (true, true)] {
        let repo = Repo::new();
        if hostile {
            fs::write(repo.main.join(".gitattributes"), "*.bin diff=fake\n").unwrap();
            git_ok(&repo.main, &["add", ".gitattributes"]);
            git_ok(&repo.main, &["commit", "-q", "-m", "attrs"]);
        }
        let base = git_ok(&repo.main, &["rev-parse", "HEAD"]);
        let wt = if linked {
            repo.linked_worktree("feat")
        } else {
            repo.main.clone()
        };

        fs::write(wt.join("app.txt"), "line1\nstashed\nline3\nline4\n").unwrap();
        git_ok(&wt, &["stash", "push", "-q", "-m", "saved"]);

        if hostile {
            for (k, v) in [
                ("diff.noprefix", "true"),
                ("diff.mnemonicPrefix", "true"),
                ("diff.context", "1"),
                ("diff.algorithm", "histogram"),
                ("diff.interHunkContext", "5"),
                ("color.ui", "always"),
                ("diff.renames", "false"),
                ("diff.fake.textconv", "echo FAKE-TEXTCONV"),
                ("core.splitIndex", "true"),
            ] {
                git_ok(&wt, &["config", k, v]);
            }
            git_ok(&wt, &["update-index", "--split-index"]);
        }

        apply_all_change_kinds(&wt);
        git_ok(&wt, &["add", "app.txt"]);

        if hostile {
            let common = wt.join(git_ok(&wt, &["rev-parse", "--git-common-dir"]));
            let hooks = common.join("hooks");
            fs::create_dir_all(&hooks).unwrap();
            let hook = hooks.join("post-index-change");
            fs::write(
                &hook,
                format!("#!/bin/sh\necho ran > {}/HOOK_RAN\n", wt.display()),
            )
            .unwrap();
            fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let before = snapshot_worktree(&wt);
        let runner: &dyn CommandRunner = if hostile {
            &EnvRunner("GIT_DIFF_OPTS", "-U1")
        } else {
            &SandboxRunner
        };
        let tree = capture_tree(&wt, runner).unwrap();
        let from = base_commit(&wt, "refs/heads/main", runner).unwrap();
        let changed = changed_paths(&wt, &from, &tree, runner).unwrap();

        assert_eq!(
            snapshot_worktree(&wt),
            before,
            "linked={linked} hostile={hostile}"
        );
        assert!(!wt.join("HOOK_RAN").exists());
        assert_eq!(from, base);
        assert_eq!(
            changed,
            [
                "app.txt",
                "delete-me.txt",
                "empty.txt",
                "latin1.txt",
                "logo.bin",
                "new.txt",
                "rename-me.txt",
                "renamed.txt",
                "run.sh"
            ]
        );

        let replay = TempDir::new().unwrap();
        git_ok(
            &repo.main,
            &[
                "-c",
                "core.hooksPath=/dev/null",
                "worktree",
                "add",
                "--detach",
                replay.0.to_str().unwrap(),
                &base,
            ],
        );
        git_ok(
            &replay.0,
            &[
                "-c",
                "core.hooksPath=/dev/null",
                "read-tree",
                "--reset",
                "-u",
                &tree,
            ],
        );
        assert_eq!(
            snapshot_tree(&replay.0, &[]),
            snapshot_tree(&wt, &["debug.log", "build"])
        );
        git_ok(
            &repo.main,
            &["worktree", "remove", "--force", replay.0.to_str().unwrap()],
        );
    }
}

#[test]
fn files_are_put_back_as_they_were() {
    let repo = Repo::new();
    let wt = repo.linked_worktree("back");
    apply_all_change_kinds(&wt);
    git_ok(&wt, &["add", "app.txt"]);
    let before = snapshot_worktree(&wt);
    let tree = capture_tree(&wt, &SandboxRunner).unwrap();

    fs::write(wt.join("app.txt"), "tried\n").unwrap();
    fs::write(wt.join("new.txt"), "tried\n").unwrap();
    fs::remove_file(wt.join("logo.bin")).unwrap();
    fs::remove_file(wt.join("empty.txt")).unwrap();
    fs::create_dir(wt.join("empty.txt")).unwrap();
    fs::write(wt.join("empty.txt/inside.txt"), "tried\n").unwrap();
    fs::set_permissions(wt.join("run.sh"), fs::Permissions::from_mode(0o644)).unwrap();
    // It shows only once the list of ignored files is as it was.
    fs::write(wt.join(".gitignore"), "*.log\nbuild/\nhidden\n").unwrap();
    fs::create_dir(wt.join("trial")).unwrap();
    fs::write(wt.join("trial/hidden"), "tried\n").unwrap();

    put_back(&wt, &tree, &SandboxRunner).unwrap();
    assert_eq!(snapshot_worktree(&wt), before);

    let gone = "0123456789012345678901234567890123456789";
    fs::write(wt.join("app.txt"), "tried\n").unwrap();
    assert!(put_back(&wt, gone, &SandboxRunner).is_err());
}

#[test]
fn equal_files_give_equal_trees_and_work_is_measured_from_where_the_branch_began() {
    let repo = Repo::new();
    let wt = repo.linked_worktree("steps");
    let base = || base_commit(&wt, "refs/heads/main", &SandboxRunner).unwrap();
    let capture = || capture_tree(&wt, &SandboxRunner).unwrap();
    let changed = |from: &str, to: &str| changed_paths(&wt, from, to, &SandboxRunner).unwrap();

    fs::write(wt.join("debug.log"), "ignored\n").unwrap();
    assert!(changed(&base(), &capture()).is_empty());

    commit_file(&repo.main, "main_only.txt", "from main\n");
    fs::write(wt.join("step1.txt"), "s1\n").unwrap();
    let first = capture();
    assert_eq!(base(), repo.base);
    assert_eq!(changed(&base(), &first), ["step1.txt"]);
    assert_eq!(capture(), first);

    fs::write(wt.join("step2.txt"), "s2\n").unwrap();
    let second = capture();
    assert_ne!(second, first);
    assert_eq!(changed(&first, &second), ["step2.txt"]);
}

#[test]
fn sparse_cone_and_git_add_failure_leave_working_copy_unchanged() {
    let repo = Repo::new();
    commit_file(&repo.main, "areas/a/in.txt", "in\n");
    commit_file(&repo.main, "areas/b/out.txt", "out\n");
    let wt = repo.linked_worktree("sparse");
    git_ok(&wt, &["sparse-checkout", "set", "--cone", "areas/a"]);
    fs::create_dir_all(wt.join("areas/b")).unwrap();
    fs::write(wt.join("areas/b/extra.txt"), "outside\n").unwrap();
    let tree = capture_tree(&wt, &SandboxRunner).unwrap();
    assert_eq!(
        changed_paths(&wt, "HEAD", &tree, &SandboxRunner).unwrap(),
        ["areas/b/extra.txt"]
    );

    fs::write(wt.join("areas/a/in.txt"), "tried\n").unwrap();
    fs::write(wt.join("areas/b/extra.txt"), "tried\n").unwrap();
    put_back(&wt, &tree, &SandboxRunner).unwrap();
    let read = |file: &str| fs::read_to_string(wt.join(file)).unwrap_or_default();
    assert_eq!(read("areas/a/in.txt"), "in\n");
    assert_eq!(read("areas/b/extra.txt"), "outside\n");
    assert!(!wt.join("areas/b/out.txt").exists());

    struct FailAdd;
    impl CommandRunner for FailAdd {
        fn run(&self, program: &str, args: &[&str], options: RunOptions<'_>) -> CommandOutput {
            if program == "git" && args.contains(&"add") {
                return CommandOutput {
                    code: 128,
                    stdout: String::new(),
                    stderr: "fatal: add boom".into(),
                };
            }
            SandboxRunner.run(program, args, options)
        }
    }
    let before = snapshot_worktree(&wt);
    let err = capture_tree(&wt, &FailAdd).unwrap_err();
    assert!(err.message.contains("add boom"));
    assert_eq!(snapshot_worktree(&wt), before);
}

#[test]
fn edits_in_a_repository_inside_are_refused_until_they_are_committed_there() {
    let repo = Repo::new();
    let wt = repo.linked_worktree("nested");
    // What the person's settings say about submodules does not hide anything.
    git_ok(&wt, &["config", "diff.ignoreSubmodules", "all"]);
    let inner = wt.join("vendor/in ner");
    fs::create_dir_all(&inner).unwrap();
    git_ok(&inner, &["init", "-q", "-b", "main"]);
    commit_file(&inner, "a.txt", "one");
    let before = capture_tree(&wt, &SandboxRunner).unwrap();

    for name in ["a.txt", "new.txt"] {
        fs::write(inner.join(name), "two").unwrap();
        let refused = capture_tree(&wt, &SandboxRunner).unwrap_err().message;
        assert!(
            refused.contains("vendor/in ner") && refused.contains("commit them there"),
            "{refused}"
        );
        commit_file(&inner, name, "two");
        assert_ne!(capture_tree(&wt, &SandboxRunner).unwrap(), before);
    }
}
