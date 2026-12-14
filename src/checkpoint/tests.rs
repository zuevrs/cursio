//! Tests of checkpoints, against real temporary repositories: what a person's own git says is what they are checked by.

use super::*;

#[cfg(windows)]
mod on_windows;

/// A repository in a folder of its own, taken away when the test is done. The test is skipped where there is no git.
struct Project {
    base: PathBuf,
    dir: PathBuf,
}

impl Project {
    fn new(name: &str) -> Option<Project> {
        static MADE: AtomicU32 = AtomicU32::new(0);
        if crate::disk::git().is_none() {
            println!("SKIPPED: git is not here");
            return None;
        }
        let base = std::env::temp_dir().join(format!("cursio-checkpoint-{name}-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("work")).unwrap();
        let base = crate::os_fs::canonical(&base).unwrap();
        let project = Project { dir: base.join("work"), base };
        project.run(&["init", "-q"]);
        // What the code under test asks git is not given `-c core.autocrlf=false` as the fixture's own commands are: a test
        // does not read the settings of whoever runs it.
        project.run(&["config", "core.autocrlf", "false"]);
        Some(project)
    }

    fn folder(name: &str) -> Option<Project> {
        static MADE: AtomicU32 = AtomicU32::new(0);
        if crate::disk::git().is_none() {
            println!("SKIPPED: git is not here");
            return None;
        }
        let base = std::env::temp_dir().join(format!("cursio-checkpoint-folder-{name}-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("work")).unwrap();
        let base = crate::os_fs::canonical(&base).unwrap();
        Some(Project { dir: base.join("work"), base })
    }

    /// What git said, as a person's own git would say it: with an identity, with nothing of the person's hooks and nothing of
    /// their global settings (a home that signs every commit with a key that is not loaded stops a fixture without saying so).
    fn git_in(&self, dir: &Path, args: &[&str]) -> std::process::Output {
        let mut command = Command::new(crate::disk::git().unwrap());
        command
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"])
            .args(["-c", "core.hooksPath=/dev/null", "-c", "protocol.file.allow=always", "-c", "core.autocrlf=false"])
            .args(args)
            .current_dir(dir)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE");
        crate::testkit::git::hermetic(&mut command).output().unwrap()
    }

    fn git(&self, args: &[&str]) -> Vec<u8> {
        let output = self.git_in(&self.dir, args);
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
        output.stdout
    }

    fn run(&self, args: &[&str]) -> String {
        String::from_utf8_lossy(&self.git(args)).trim().to_string()
    }

    fn ok(&self, args: &[&str]) -> bool {
        self.git_in(&self.dir, args).status.success()
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.dir.join(rel)
    }

    fn write(&self, rel: &str, text: &str) {
        self.write_bytes(rel, text.as_bytes());
    }

    fn write_bytes(&self, rel: &str, bytes: &[u8]) {
        let path = self.path(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.path(rel)).unwrap()
    }

    fn remove(&self, rel: &str) {
        std::fs::remove_file(self.path(rel)).unwrap();
    }

    fn exists(&self, rel: &str) -> bool {
        std::fs::symlink_metadata(self.path(rel)).is_ok()
    }

    #[cfg(unix)]
    fn set_exec(&self, rel: &str, on: bool) {
        std::fs::set_permissions(self.path(rel), std::fs::Permissions::from_mode(if on { 0o755 } else { 0o644 })).unwrap();
    }

    #[cfg(unix)]
    fn is_exec(&self, rel: &str) -> bool {
        std::fs::metadata(self.path(rel)).unwrap().permissions().mode() & 0o111 != 0
    }

    fn commit_all(&self, message: &str) {
        self.run(&["add", "-A"]);
        self.run(&["commit", "-q", "-m", message]);
    }

    fn snap(&self, scope: &str, label: &str) -> Checkpoint {
        snapshot(&self.dir, scope, label).unwrap()
    }

    /// The paths in a commit's tree.
    fn paths_of(&self, commit: &str) -> Vec<String> {
        let out = self.git(&["ls-tree", "-r", "--name-only", "-z", commit]);
        out.split(|byte| *byte == 0).filter(|path| !path.is_empty()).map(|path| String::from_utf8_lossy(path).into_owned()).collect()
    }

    fn mode_of(&self, commit: &str, rel: &str) -> String {
        self.run(&["ls-tree", commit, "--", rel]).split(' ').next().unwrap_or("").to_string()
    }

    fn show(&self, spec: &str) -> Vec<u8> {
        self.git(&["cat-file", "blob", spec])
    }

    /// What a turn changed, as `M a.txt` lines, in the order git tells them.
    fn changes(&self, a: &Checkpoint, b: &Checkpoint) -> Vec<String> {
        turn_diff(&self.dir, &a.commit, &b.commit).unwrap().iter().map(|change| format!("{} {}", change.kind.letter(), change.path)).collect()
    }

    /// Another repository, added to this one as a submodule at `sub`.
    fn add_submodule(&self) {
        let other = self.base.join("other");
        std::fs::create_dir_all(&other).unwrap();
        self.git_in(&other, &["init", "-q"]);
        std::fs::write(other.join("inner.txt"), "inner\n").unwrap();
        self.git_in(&other, &["add", "-A"]);
        let made = self.git_in(&other, &["commit", "-q", "-m", "inner"]);
        assert!(made.status.success());
        self.run(&["submodule", "add", "-q", other.to_str().unwrap(), "sub"]);
        self.run(&["commit", "-q", "-m", "with a submodule"]);
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let shadow = shadow_git_dir_in(&shadows_dir(), &self.dir);
        let _ = std::fs::remove_dir_all(shadow);
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

/// A folder with no git in it.
fn scratch(name: &str) -> PathBuf {
    static MADE: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("cursio-checkpoint-scratch-{name}-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    crate::os_fs::canonical(&dir).unwrap()
}

#[cfg(unix)]
#[test]
fn a_hook_that_leaves_something_running_does_not_hold_git_up() {
    let Some(project) = Project::new("held") else { return };
    project.write("a.txt", "one\n");
    project.commit_all("first");
    // A hook that starts something in the background that keeps git's output open. (This repository's own hooks are used,
    // whatever the person's git config says.)
    let hooks = project.path(".git/hooks");
    let hook = crate::testkit::stage::executable(&hooks.join("reference-transaction"), "#!/bin/sh\nsleep 12 &\n");
    // The hook has never been run, and the system holds the first run of a program back, one at a time over the whole Mac: 11.8 s were
    // seen in a queue of them, and the 9 s below are for what git waits for the hook's leftover, not for that queue. It is run once here
    // (its leftover is a sleep with no output open, which nothing waits for), so that the run that is timed is not its first.
    crate::testkit::stage::first_run(&hook);
    project.run(&["config", "core.hooksPath", hooks.to_str().unwrap()]);
    let began = Instant::now();
    let said = Git::new(&project.dir, Duration::from_secs(30)).say(&["update-ref", "refs/cursio/held", "HEAD"], None).unwrap();
    let took = began.elapsed();
    assert_eq!(said.code, 0, "{}", said.err);
    assert!(took < crate::testkit::slack_below(Duration::from_secs(9), Duration::from_secs(12)), "git was waited for after it had ended, for what its hook left running: {took:?}");
}

// ---- making one -------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn a_checkpoint_holds_the_files_git_would_add_and_changes_nothing_of_the_persons() {
    let Some(p) = Project::new("holds") else { return };
    p.write(".gitignore", "ignored/\n*.o\n");
    p.write("a.txt", "one\n");
    p.write("b.txt", "two\n");
    p.write("script.sh", "#!/bin/sh\n");
    p.set_exec("script.sh", true);
    p.commit_all("first");
    // The person's own state: an edit that is not staged, one that is, a new file, a binary, a big file, an
    // executable, and what is ignored.
    p.write("a.txt", "one, edited\n");
    p.write("b.txt", "two, staged\n");
    p.run(&["add", "b.txt"]);
    p.write("new.txt", "new\n");
    let binary: Vec<u8> = (0..=255u8).chain([0, 0, 255]).collect();
    p.write_bytes("bin.dat", &binary);
    p.write_bytes("big.txt", &vec![b'x'; 3 << 20]);
    p.write("run.sh", "#!/bin/sh\n");
    p.set_exec("run.sh", true);
    p.write("ignored/x.txt", "x\n");
    p.write("obj.o", "o\n");
    p.run(&["status", "--porcelain"]); // refreshes the index, so that it does not change by itself under the checks below
    let state = |p: &Project| {
        (
            p.run(&["rev-parse", "HEAD"]),
            p.run(&["for-each-ref", "refs/heads", "refs/tags"]),
            p.run(&["--no-optional-locks", "status", "--porcelain", "--ignored"]),
            std::fs::read(p.path(".git/index")).unwrap(),
        )
    };
    let before = state(&p);
    let made = p.snap("pane-1", "1-start");
    assert!(before == state(&p), "HEAD, the branches, the status and the index file are all as they were");

    // What is in it: tracked and untracked files, not what is ignored; content and modes as they are in the tree.
    assert_eq!(
        p.paths_of(&made.commit),
        [".gitignore", "a.txt", "b.txt", "big.txt", "bin.dat", "new.txt", "run.sh", "script.sh"]
    );
    assert_eq!(p.show(&format!("{}:a.txt", made.commit)), b"one, edited\n");
    assert_eq!(p.show(&format!("{}:bin.dat", made.commit)), binary);
    assert_eq!(p.show(&format!("{}:big.txt", made.commit)).len(), 3 << 20);
    assert_eq!(p.mode_of(&made.commit, "script.sh"), "100755");
    assert_eq!(p.mode_of(&made.commit, "run.sh"), "100755");
    assert_eq!(p.mode_of(&made.commit, "a.txt"), "100644");
    // It is HEAD's child, on no branch, and kept by one ref of its own.
    assert_eq!(p.run(&["rev-parse", &format!("{}^", made.commit)]), before.0);
    assert_eq!(p.run(&["branch", "--contains", &made.commit]), "");
    assert_eq!(
        p.run(&["for-each-ref", "--format=%(refname) %(objectname)", "refs/cursio"]),
        format!("refs/cursio/checkpoints/pane-1/1 {}", made.commit)
    );
    assert_eq!((made.scope.as_str(), made.n, made.label.as_str(), made.kind, made.turn), ("pane-1", 1, "1-start", Kind::Start, Some(1)));
    assert!(made.left_out.is_empty() && made.notes.is_empty());
    // Two more are two more refs, counted up.
    assert_eq!(p.snap("pane-1", "manual").n, 2);
    assert_eq!(p.snap("pane-1", "manual").n, 3);
}

#[test]
fn a_repository_with_no_commit_gets_a_checkpoint_with_no_parent() {
    let Some(p) = Project::new("empty") else { return };
    p.write("a.txt", "hello\n");
    let made = p.snap("s", "1-start");
    assert_eq!(p.run(&["rev-list", "--parents", "-n1", &made.commit]), made.commit, "no parent: there was no HEAD");
    assert_eq!(p.paths_of(&made.commit), ["a.txt"]);
    assert!(!p.ok(&["rev-parse", "--verify", "-q", "HEAD"]), "HEAD still has nothing");
    // And an empty folder is a repository with nothing in it: a checkpoint of nothing.
    let nothing = Project::new("nothing").unwrap();
    assert!(nothing.paths_of(&nothing.snap("s", "manual").commit).is_empty());
}

// Stays on Unix: the folder is shut with the mode `0o555` so that a new file cannot be made in it (and `geteuid` says whether the person may write where they like), and a Windows has no mode that shuts a folder.
#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_put_back_says_why_in_plain_words_and_is_left_as_it_is() {
    use std::os::unix::fs::PermissionsExt;
    // A super-user writes where it likes: there is no refusal to say.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let Some(p) = Project::new("unwritable") else { return };
    p.write("sub/a.txt", "one\n");
    p.commit_all("base");
    let start = p.snap("s", "1-start");
    p.write("sub/a.txt", "two\n");
    let end = p.snap("s", "1-end");
    // The folder takes no new file, so the old one cannot be put beside the new.
    let folder = p.path("sub");
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    let undone = undo(&p.dir, &start, &end, &[]);
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    let report = undone.unwrap();
    assert!(report.restored.is_empty(), "{:?}", report.restored);
    assert_eq!(report.skipped, [Skipped { path: "sub/a.txt".into(), why: Why::Failed("permission was denied".into()) }]);
    assert_eq!(report.skipped[0].why.words(), "could not be written: permission was denied");
    assert_eq!(p.read("sub/a.txt"), "two\n", "a file that was not put back is as the agent left it");
}

#[test]
fn a_store_that_cannot_be_made_says_why_in_plain_words() {
    let Some(p) = Project::new("noshadow") else { return };
    // A file where the folder of the stores should be.
    let file = p.base.join("in-the-way");
    std::fs::write(&file, "x").unwrap();
    let said = Repo::open_shadow(&p.dir, &file, &Limits::default()).expect_err("no store can be made inside a file");
    assert_eq!(said.to_string(), "git: shadow store: part of the path is not a folder");
}

#[test]
fn a_detached_head_is_the_parent_and_stays_where_it_is() {
    let Some(p) = Project::new("detached") else { return };
    p.write("a.txt", "1\n");
    p.commit_all("one");
    p.write("a.txt", "2\n");
    p.commit_all("two");
    p.run(&["checkout", "-q", "--detach", "HEAD~1"]);
    p.write("a.txt", "edited\n");
    let head = p.run(&["rev-parse", "HEAD"]);
    let made = p.snap("s", "1-start");
    assert_eq!(p.run(&["rev-parse", &format!("{}^", made.commit)]), head);
    assert_eq!(p.run(&["rev-parse", "HEAD"]), head);
    assert!(!p.ok(&["symbolic-ref", "-q", "HEAD"]), "still detached");
    assert_eq!(p.show(&format!("{}:a.txt", made.commit)), b"edited\n");
}

#[test]
fn a_submodule_is_kept_as_the_commit_it_is_at_and_its_files_are_not_followed_or_moved_back() {
    let Some(p) = Project::new("submodule") else { return };
    p.write("main.txt", "main\n");
    p.add_submodule();
    p.commit_all("base");
    let start = p.snap("s", "1-start");
    assert_eq!(p.mode_of(&start.commit, "sub"), "160000");
    assert!(!p.paths_of(&start.commit).iter().any(|path| path.starts_with("sub/")), "its files are its own");
    // The agent changes a file here and makes a commit in the submodule, which moves it.
    p.write("main.txt", "main, edited\n");
    let sub = p.path("sub");
    let moved = p.git_in(&sub, &["commit", "-q", "--allow-empty", "-m", "moved"]);
    assert!(moved.status.success(), "{}", String::from_utf8_lossy(&moved.stderr));
    let inner_head = String::from_utf8_lossy(&p.git_in(&sub, &["rev-parse", "HEAD"]).stdout).trim().to_string();
    let end = p.snap("s", "1-end");
    assert_eq!(p.changes(&start, &end), ["M main.txt", "M sub"]);
    let report = undo(&p.dir, &start, &end, &[]).unwrap();
    assert_eq!(report.restored, ["main.txt"]);
    assert_eq!(report.skipped, [Skipped { path: "sub".into(), why: Why::Submodule }]);
    assert_eq!(p.read("main.txt"), "main\n");
    let after = String::from_utf8_lossy(&p.git_in(&sub, &["rev-parse", "HEAD"]).stdout).trim().to_string();
    assert_eq!(after, inner_head, "the submodule is where the agent left it");
}

// ---- turns ------------------------------------------------------------------------------------------------------

#[test]
fn a_turn_is_what_the_agent_changed_and_not_what_the_person_did_between_turns() {
    let Some(p) = Project::new("turns") else { return };
    for name in ["a.txt", "b.txt", "c.txt", "d.txt"] {
        p.write(name, "base\n");
    }
    p.commit_all("base");
    let start1 = on_turn_start("pane-4", &p.dir).unwrap().unwrap();
    p.write("a.txt", "agent\n");
    p.write("e.txt", "made\n");
    p.remove("b.txt");
    let end1 = on_turn_end("pane-4", &p.dir).unwrap().unwrap();
    p.write("d.txt", "the person\n");
    let start2 = on_turn_start("pane-4", &p.dir).unwrap().unwrap();
    p.write("c.txt", "agent again\n");
    let end2 = on_turn_end("pane-4", &p.dir).unwrap().unwrap();

    assert_eq!(p.changes(&start1, &end1), ["M a.txt", "D b.txt", "A e.txt"]);
    assert_eq!(p.changes(&end1, &start2), ["M d.txt"], "what the person did between the turns is not the agent's");
    assert_eq!(p.changes(&start2, &end2), ["M c.txt"]);
    // They are counted up, and a turn's two belong together.
    let labels: Vec<(u32, String)> = list(&p.dir, "pane-4").unwrap().into_iter().map(|one| (one.n, one.label)).collect();
    assert_eq!(labels, [(1, "1-start".to_string()), (2, "1-end".into()), (3, "2-start".into()), (4, "2-end".into())]);
    let turns = turns(&p.dir, "pane-4").unwrap();
    assert_eq!(turns.iter().map(|turn| turn.n).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(turns[0].start.as_ref().map(|one| &one.commit), Some(&start1.commit));
    assert_eq!(turns[1].end.as_ref().map(|one| &one.commit), Some(&end2.commit));
    // A stop with no turn open (said twice, or heard from before the checkpoints were on) makes nothing.
    assert_eq!(on_turn_end("pane-4", &p.dir).unwrap(), None);
    assert_eq!(list(&p.dir, "pane-4").unwrap().len(), 4);
    // The text of one file's change is asked for when it is wanted.
    let change = turn_diff(&p.dir, &start1.commit, &end1.commit).unwrap().into_iter().next().unwrap();
    let text = patch(&p.dir, &start1.commit, &end1.commit, &change).unwrap();
    assert!(text.contains("-base") && text.contains("+agent") && text.contains("a/a.txt"), "{text}");
}

#[test]
fn two_scopes_count_their_own_turns() {
    let Some(p) = Project::new("scopes") else { return };
    p.write("a.txt", "1\n");
    p.commit_all("base");
    let first = on_turn_start("pane-1", &p.dir).unwrap().unwrap();
    let other = on_turn_start("pane-2", &p.dir).unwrap().unwrap();
    on_turn_end("pane-2", &p.dir).unwrap();
    let again = on_turn_start("pane-2", &p.dir).unwrap().unwrap();
    assert_eq!((first.label.as_str(), first.n), ("1-start", 1));
    assert_eq!((other.label.as_str(), other.n), ("1-start", 1), "each scope begins at one");
    assert_eq!((again.label.as_str(), again.n), ("2-start", 3));
    assert_eq!(scopes(&p.dir).unwrap(), ["pane-1", "pane-2"]);
    assert_eq!(list(&p.dir, "pane-1").unwrap().len(), 1);
    assert_eq!(list(&p.dir, "pane-2").unwrap().len(), 3);
    assert!(list(&p.dir, "pane-3").unwrap().is_empty());
    // `pane-1` is not a prefix of `pane-10`.
    on_turn_start("pane-10", &p.dir).unwrap();
    assert_eq!(list(&p.dir, "pane-1").unwrap().len(), 1);
    // A turn left open in one scope is not another scope's to end.
    assert!(on_turn_end("pane-1", &p.dir).unwrap().is_some());
    assert_eq!(on_turn_end("pane-1", &p.dir).unwrap(), None);
}

// ---- undo -------------------------------------------------------------------------------------------------------

/// A project and one turn of an agent in it: the files before, the files after.
#[cfg(unix)]
fn a_turn_of_an_agent(name: &str) -> Option<(Project, Checkpoint, Checkpoint)> {
    let p = Project::new(name)?;
    p.write("keep.txt", "keep\n");
    p.write("edit.txt", "before\n");
    p.write("gone.txt", "gone\n");
    p.write("gone.sh", "#!/bin/sh\n");
    p.set_exec("gone.sh", true);
    p.write("tool.sh", "#!/bin/sh\n");
    p.write("src/lib.txt", "lib\n");
    p.commit_all("base");
    p.write("person.txt", "the person's own, not committed\n");
    let start = on_turn_start("s", &p.dir).unwrap().unwrap();
    p.write("edit.txt", "after\n");
    p.remove("gone.txt");
    p.remove("gone.sh");
    p.write("made/deep/new.txt", "new\n");
    p.write("src/also.txt", "also\n");
    p.set_exec("tool.sh", true);
    let end = on_turn_end("s", &p.dir).unwrap().unwrap();
    Some((p, start, end))
}

#[cfg(unix)]
#[test]
fn undo_puts_back_what_the_agent_changed_and_takes_away_what_it_made() {
    let Some((p, start, end)) = a_turn_of_an_agent("undo") else { return };
    let report = undo(&p.dir, &start, &end, &[]).unwrap();
    assert_eq!(report.restored, ["edit.txt", "gone.sh", "gone.txt", "tool.sh"]);
    assert_eq!(report.deleted, ["made/deep/new.txt", "src/also.txt"]);
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    assert_eq!(p.read("edit.txt"), "before\n");
    assert_eq!(p.read("gone.txt"), "gone\n");
    assert!(p.is_exec("gone.sh") && !p.is_exec("tool.sh"), "the executable bit is as it was");
    assert!(!p.exists("made"), "the folders that the agent made, and that are empty now, are gone with its file");
    assert!(p.exists("src/lib.txt") && !p.exists("src/also.txt"));
    assert_eq!(p.read("person.txt"), "the person's own, not committed\n");
    assert_eq!(tree_now(&p.dir).unwrap(), start.tree, "the files are what they were when the turn began");
    // The checkpoints around it, and that they are a turn of their own.
    let (before, after) = (report.before.unwrap(), report.after.unwrap());
    assert_eq!((before.label.as_str(), after.label.as_str()), ("1-before-undo", "1-after-undo"));
    assert_eq!((before.kind, after.kind), (Kind::BeforeUndo, Kind::AfterUndo));
    assert_eq!((before.tree.as_str(), after.tree.as_str()), (end.tree.as_str(), start.tree.as_str()));
    // A plan says the same and writes nothing.
    let plan = undo_plan(&p.dir, &start, &end, &[]).unwrap();
    assert!(plan.restored.is_empty() && plan.deleted.is_empty(), "it is already back");
}

#[cfg(unix)]
#[test]
fn a_plan_says_what_undo_would_do_and_does_none_of_it() {
    let Some((p, start, end)) = a_turn_of_an_agent("plan") else { return };
    let checkpoints = list(&p.dir, "s").unwrap().len();
    let plan = undo_plan(&p.dir, &start, &end, &[]).unwrap();
    assert_eq!(plan.restored, ["edit.txt", "gone.sh", "gone.txt", "tool.sh"]);
    assert_eq!(plan.deleted, ["made/deep/new.txt", "src/also.txt"]);
    assert!(plan.before.is_none() && plan.after.is_none());
    assert_eq!(p.read("edit.txt"), "after\n");
    assert!(p.exists("made/deep/new.txt") && !p.exists("gone.txt"));
    assert_eq!(list(&p.dir, "s").unwrap().len(), checkpoints, "no checkpoint is made by a plan");
}

#[test]
fn undo_leaves_what_the_person_changed_since_and_force_overwrites_it_per_path() {
    let Some(p) = Project::new("conflict") else { return };
    p.write("a.txt", "a\n");
    p.write("b.txt", "b\n");
    p.commit_all("base");
    let start = on_turn_start("s", &p.dir).unwrap().unwrap();
    p.write("a.txt", "a, agent\n");
    p.write("b.txt", "b, agent\n");
    p.write("new.txt", "made by the agent\n");
    let end = on_turn_end("s", &p.dir).unwrap().unwrap();
    // Afterwards the person works on two of the three.
    p.write("a.txt", "a, the person\n");
    p.write("new.txt", "made by the agent, and kept by the person\n");
    let report = undo(&p.dir, &start, &end, &[]).unwrap();
    assert_eq!(report.restored, ["b.txt"]);
    assert!(report.deleted.is_empty());
    assert_eq!(report.skipped.iter().map(|one| (one.path.as_str(), one.why.clone())).collect::<Vec<_>>(), [("a.txt", Why::Changed), ("new.txt", Why::Changed)]);
    assert_eq!(report.conflicts(), ["a.txt", "new.txt"]);
    assert_eq!(p.read("a.txt"), "a, the person\n");
    assert_eq!(p.read("new.txt"), "made by the agent, and kept by the person\n");
    assert_eq!(p.read("b.txt"), "b\n");
    // One of them is forced; the other is still left. What the force overwrote is in the checkpoint before.
    let forced = undo(&p.dir, &start, &end, &["a.txt".to_string()]).unwrap();
    assert_eq!(forced.restored, ["a.txt"]);
    assert_eq!(p.read("a.txt"), "a\n");
    assert_eq!(p.read("new.txt"), "made by the agent, and kept by the person\n");
    assert_eq!(forced.conflicts(), ["new.txt"]);
    assert_eq!(p.show(&format!("{}:a.txt", forced.before.unwrap().commit)), b"a, the person\n");
    // Forcing what the agent made takes it away, and the checkpoint before has it too.
    let last = undo(&p.dir, &start, &end, &["new.txt".to_string()]).unwrap();
    assert_eq!(last.deleted, ["new.txt"]);
    assert!(!p.exists("new.txt"));
    assert_eq!(p.show(&format!("{}:new.txt", last.before.unwrap().commit)), b"made by the agent, and kept by the person\n");
}

#[cfg(unix)]
#[test]
fn undo_of_an_undo_brings_the_turn_back_and_still_guards_what_was_done_since() {
    let Some((p, start, end)) = a_turn_of_an_agent("redo") else { return };
    let first = undo(&p.dir, &start, &end, &[]).unwrap();
    assert_eq!(tree_now(&p.dir).unwrap(), start.tree);
    let (before, after) = (first.before.unwrap(), first.after.unwrap());
    let redo = undo(&p.dir, &before, &after, &[]).unwrap();
    assert!(redo.skipped.is_empty(), "{:?}", redo.skipped);
    assert_eq!(tree_now(&p.dir).unwrap(), end.tree, "the agent's turn is back, file for file");
    assert_eq!(p.read("edit.txt"), "after\n");
    assert_eq!(p.read("made/deep/new.txt"), "new\n");
    // Take it back again; now the person edits a file that the redo would put back.
    let second = undo(&p.dir, &start, &end, &[]).unwrap();
    p.write("edit.txt", "the person, after the second undo\n");
    let (before, after) = (second.before.unwrap(), second.after.unwrap());
    let redo = undo(&p.dir, &before, &after, &[]).unwrap();
    assert_eq!(redo.conflicts(), ["edit.txt"]);
    assert_eq!(p.read("edit.txt"), "the person, after the second undo\n");
    assert!(redo.restored.contains(&"made/deep/new.txt".to_string()));
}

#[cfg(unix)]
#[test]
fn undo_of_a_turn_that_is_back_says_so_and_makes_no_checkpoint() {
    let Some((p, start, end)) = a_turn_of_an_agent("twice") else { return };
    undo(&p.dir, &start, &end, &[]).unwrap();
    let made = list(&p.dir, "s").unwrap().len();
    let again = undo(&p.dir, &start, &end, &[]).unwrap();
    assert!(again.restored.is_empty() && again.deleted.is_empty());
    assert_eq!(again.skipped.len(), 6);
    assert!(again.skipped.iter().all(|one| one.why == Why::AlreadyBack), "{:?}", again.skipped);
    assert!(again.before.is_none() && again.after.is_none());
    assert_eq!(list(&p.dir, "s").unwrap().len(), made);
}

// Stays on Unix: what is tested is a symbolic link (`x.txt`, `lnk`) and the executable bit of `tool.sh`; a Windows makes no link without the right to, and its git keeps no executable bit (`core.filemode`).
#[cfg(unix)]
#[test]
fn undo_handles_a_rename_a_link_a_file_that_became_a_link_and_the_executable_bit() {
    let Some(p) = Project::new("kinds") else { return };
    let body: String = (1..=12).map(|line| format!("line {line}\n")).collect();
    p.write("old.txt", &body);
    p.write("x.txt", "regular\n");
    p.write("a.txt", "a\n");
    p.write("tool.sh", "#!/bin/sh\n");
    p.set_exec("tool.sh", true);
    p.commit_all("base");
    let start = on_turn_start("s", &p.dir).unwrap().unwrap();
    std::fs::rename(p.path("old.txt"), p.path("new.txt")).unwrap();
    p.write("new.txt", &body.replace("line 7", "line seven"));
    p.remove("x.txt");
    crate::os_fs::symlink("a.txt", p.path("x.txt")).unwrap();
    crate::os_fs::symlink("a.txt", p.path("lnk")).unwrap();
    p.set_exec("tool.sh", false);
    let end = on_turn_end("s", &p.dir).unwrap().unwrap();

    let changes = turn_diff(&p.dir, &start.commit, &end.commit).unwrap();
    let of = |path: &str| changes.iter().find(|change| change.path == path).unwrap_or_else(|| panic!("no {path} in {changes:?}"));
    assert_eq!((of("new.txt").kind, of("new.txt").from.as_deref()), (ChangeKind::Renamed, Some("old.txt")));
    assert_eq!(of("x.txt").kind, ChangeKind::TypeChanged);
    assert_eq!((of("x.txt").old_mode(), of("x.txt").new_mode()), (Some(0o100644), Some(0o120000)));
    assert_eq!(of("lnk").kind, ChangeKind::Added);
    assert!(of("tool.sh").mode_only() && (of("tool.sh").old_mode(), of("tool.sh").new_mode()) == (Some(0o100755), Some(0o100644)));

    let report = undo(&p.dir, &start, &end, &[]).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    assert_eq!(report.restored, ["old.txt", "tool.sh", "x.txt"]);
    assert_eq!(report.deleted, ["lnk", "new.txt"]);
    assert_eq!(p.read("old.txt"), body);
    assert!(!p.exists("new.txt") && !p.exists("lnk"));
    assert!(std::fs::symlink_metadata(p.path("x.txt")).unwrap().is_file(), "a regular file again, and not written through the link");
    assert_eq!(p.read("x.txt"), "regular\n");
    assert_eq!(p.read("a.txt"), "a\n");
    assert!(p.is_exec("tool.sh"));
    assert_eq!(tree_now(&p.dir).unwrap(), start.tree);
}

/// The start and the end of a turn in which the agent writes `after` to `file`.
fn a_turn_that_writes(p: &Project, file: &str, after: &[u8]) -> (Checkpoint, Checkpoint) {
    let start = on_turn_start("s", &p.dir).unwrap().unwrap();
    p.write_bytes(file, after);
    (start, on_turn_end("s", &p.dir).unwrap().unwrap())
}

fn bytes_of(p: &Project, rel: &str) -> Vec<u8> {
    std::fs::read(p.path(rel)).unwrap()
}

#[cfg(unix)]
fn mode_on_disk(p: &Project, rel: &str) -> u32 {
    std::fs::metadata(p.path(rel)).unwrap().permissions().mode() & 0o777
}

#[test]
fn undo_puts_a_file_back_with_the_line_ends_that_the_attributes_ask_for() {
    let Some(p) = Project::new("eol-attributes") else { return };
    p.write(".gitattributes", "* text eol=crlf\n");
    p.write_bytes("a.txt", b"one\r\ntwo\r\n");
    p.commit_all("base");
    let (start, end) = a_turn_that_writes(&p, "a.txt", b"three\r\nfour\r\n");
    let report = undo(&p.dir, &start, &end, &[]).unwrap();
    assert_eq!((report.restored.as_slice(), report.skipped.len()), (["a.txt".to_string()].as_slice(), 0), "{:?}", report.skipped);
    assert_eq!(bytes_of(&p, "a.txt"), b"one\r\ntwo\r\n", "the blob has LF and the work tree is CRLF, as a checkout writes it");
    assert!(p.run(&["status", "--porcelain"]).is_empty(), "git sees no change either: {}", p.run(&["status", "--porcelain"]));
}

#[test]
fn undo_puts_a_file_back_with_the_line_ends_that_core_autocrlf_asks_for() {
    let Some(p) = Project::new("autocrlf") else { return };
    p.run(&["config", "core.autocrlf", "true"]);
    // Not committed: the checkpoint is what keeps it, and it is added as `core.autocrlf` adds, with LF in the blob.
    p.write_bytes("a.txt", b"one\r\ntwo\r\n");
    let (start, end) = a_turn_that_writes(&p, "a.txt", b"three\r\nfour\r\n");
    assert_eq!(p.show(&format!("{}:a.txt", start.commit)), b"one\ntwo\n", "the blob has LF");
    let report = undo(&p.dir, &start, &end, &[]).unwrap();
    assert_eq!(report.restored, ["a.txt"]);
    assert_eq!(bytes_of(&p, "a.txt"), b"one\r\ntwo\r\n");
    // `input` converts when it adds, so the blob has LF; but the file had CRLF when this turn began, and an undo gives back the bytes that the file had, not the ones that the blob has
    // (a file that comes back with other line ends than it had is a change that nobody made: the next `git diff` of it is every line). Git does not know this file (it is not committed),
    // so what stands there now is looked at, and it has CRLF.
    p.run(&["config", "core.autocrlf", "input"]);
    let (start, end) = a_turn_that_writes(&p, "a.txt", b"five\r\n");
    assert_eq!(p.show(&format!("{}:a.txt", start.commit)), b"one\ntwo\n", "the blob has LF");
    undo(&p.dir, &start, &end, &[]).unwrap();
    assert_eq!(bytes_of(&p, "a.txt"), b"one\r\ntwo\r\n", "a file that had CRLF comes back with CRLF where `input` is asked");
    // And a file that git knows and that had LF only comes back with LF only, as `input` keeps the work tree, though the agent wrote CRLF: the index says what it had.
    p.write_bytes("b.txt", b"one\ntwo\n");
    p.commit_all("b");
    let (start, end) = a_turn_that_writes(&p, "b.txt", b"five\r\n");
    undo(&p.dir, &start, &end, &[]).unwrap();
    assert_eq!(bytes_of(&p, "b.txt"), b"one\ntwo\n", "a file that had LF comes back with LF");
}

#[test]
fn undo_puts_a_file_back_with_its_ident_as_a_checkout_writes_it() {
    let Some(p) = Project::new("ident") else { return };
    p.write(".gitattributes", "*.txt ident\n");
    p.write("id.txt", "head $Id$ tail\n");
    p.commit_all("base");
    let (start, end) = a_turn_that_writes(&p, "id.txt", b"changed\n");
    let blob = p.run(&["rev-parse", &format!("{}:id.txt", start.commit)]);
    let report = undo(&p.dir, &start, &end, &[]).unwrap();
    assert_eq!(report.restored, ["id.txt"]);
    assert_eq!(p.read("id.txt"), format!("head $Id: {blob} $ tail\n"), "$Id$ is expanded with the blob's name, as git does");
}

#[test]
fn undo_puts_a_file_back_in_the_encoding_that_the_attributes_ask_for() {
    let Some(p) = Project::new("encoding") else { return };
    p.write(".gitattributes", "*.txt working-tree-encoding=UTF-16\n");
    let utf16: Vec<u8> = [0xfe, 0xff].into_iter().chain("one\n".encode_utf16().flat_map(u16::to_be_bytes)).collect();
    p.write_bytes("u.txt", &utf16);
    let (start, end) = a_turn_that_writes(&p, "u.txt", &[0xfe, 0xff, 0, b'x', 0, b'\n']);
    if p.show(&format!("{}:u.txt", start.commit)) != b"one\n" {
        println!("SKIPPED: this git does not re-encode a UTF-16 file");
        return;
    }
    let report = undo(&p.dir, &start, &end, &[]).unwrap();
    assert_eq!(report.restored, ["u.txt"]);
    let back = bytes_of(&p, "u.txt");
    let little = back.starts_with(&[0xff, 0xfe]);
    assert!(little || back.starts_with(&[0xfe, 0xff]), "it begins with a byte order mark: {back:?}");
    let units: Vec<u16> = back[2..]
        .chunks(2)
        .map(|pair| if little { u16::from_le_bytes([pair[0], pair[1]]) } else { u16::from_be_bytes([pair[0], pair[1]]) })
        .collect();
    assert_eq!(String::from_utf16(&units).unwrap(), "one\n", "UTF-16, and not the UTF-8 that git keeps");
}

#[test]
fn a_file_that_has_a_filter_is_still_left_to_git_and_is_not_converted() {
    let Some(p) = Project::new("filter") else { return };
    p.run(&["config", "filter.up.clean", "cat"]);
    p.run(&["config", "filter.up.smudge", "cat"]);
    p.write(".gitattributes", "*.txt filter=up\n");
    p.write("f.txt", "before\n");
    p.write("plain.md", "plain before\n");
    p.commit_all("base");
    let start = on_turn_start("s", &p.dir).unwrap().unwrap();
    p.write("f.txt", "after\n");
    p.write("plain.md", "plain after\n");
    let end = on_turn_end("s", &p.dir).unwrap().unwrap();
    let report = undo(&p.dir, &start, &end, &[]).unwrap();
    assert_eq!(report.restored, ["plain.md"]);
    assert_eq!(report.skipped.len(), 1, "{:?}", report.skipped);
    assert_eq!((report.skipped[0].path.as_str(), &report.skipped[0].why), ("f.txt", &Why::Filtered));
    assert_eq!(p.read("f.txt"), "after\n", "git puts that one back, and an undo does not run its program");
    assert_eq!(p.read("plain.md"), "plain before\n");
}

// Stays on Unix: what is asserted is the executable bit and the mode of the files on the disk, which a Windows has not.
#[cfg(unix)]
#[test]
fn a_project_with_no_attributes_gets_its_files_back_as_they_were_with_the_modes_it_had() {
    let Some(p) = Project::new("no-attributes") else { return };
    let odd: &[u8] = b"a\r\nb\nc\r\x00\xff\n";
    p.write_bytes("odd.bin", odd);
    p.write("tool.sh", "#!/bin/sh\n");
    p.set_exec("tool.sh", true);
    p.write("plain.txt", "plain\n");
    p.commit_all("base");
    let start = on_turn_start("s", &p.dir).unwrap().unwrap();
    p.write_bytes("odd.bin", b"changed");
    p.write("tool.sh", "#!/bin/sh\necho changed\n");
    p.remove("plain.txt");
    let end = on_turn_end("s", &p.dir).unwrap().unwrap();
    let report = undo(&p.dir, &start, &end, &[]).unwrap();
    assert_eq!(report.restored, ["odd.bin", "plain.txt", "tool.sh"]);
    assert_eq!(bytes_of(&p, "odd.bin"), odd, "the same bytes: git converts nothing here");
    assert!(p.is_exec("tool.sh") && !p.is_exec("plain.txt") && !p.is_exec("odd.bin"));
    assert_eq!(mode_on_disk(&p, "plain.txt") & 0o600, 0o600, "a new file is readable and writable by its owner");
    assert_eq!(tree_now(&p.dir).unwrap(), start.tree);
}

// Stays on Unix: the test is of the permission bits (`0o600`, `0o700`, `0o750`, ...) of the files that an undo puts back, which a Windows has not.
#[cfg(unix)]
#[test]
fn undo_keeps_the_permissions_of_a_file_it_replaces_and_gives_a_file_it_makes_what_git_recorded() {
    let Some(p) = Project::new("modes") else { return };
    let chmod = |rel: &str, mode: u32| std::fs::set_permissions(p.path(rel), std::fs::Permissions::from_mode(mode)).unwrap();
    for (rel, mode) in [("secrets.json", 0o600), ("owner.sh", 0o700), ("shared.txt", 0o664), ("run.sh", 0o750), ("gone.sh", 0o755), ("gone.txt", 0o644)] {
        p.write(rel, if rel.ends_with(".sh") { "#!/bin/sh\n" } else { "{}\n" });
        chmod(rel, mode);
    }
    p.commit_all("base");
    let start = on_turn_start("s", &p.dir).unwrap().unwrap();
    for rel in ["secrets.json", "owner.sh", "shared.txt"] {
        p.write(rel, "changed by the agent\n");
    }
    // The agent takes the executable bit off a script (git records it) and takes two files away.
    chmod("run.sh", 0o640);
    p.remove("gone.sh");
    p.remove("gone.txt");
    let end = on_turn_end("s", &p.dir).unwrap().unwrap();
    let report = undo(&p.dir, &start, &end, &[]).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    assert_eq!(mode_on_disk(&p, "secrets.json"), 0o600, "a file that was private is not made readable by an undo");
    assert_eq!(mode_on_disk(&p, "owner.sh"), 0o700, "an executable bit that only its owner has is as it was");
    assert_eq!(mode_on_disk(&p, "shared.txt"), 0o664, "what its group could do is as it was");
    assert_eq!(mode_on_disk(&p, "run.sh"), 0o750, "git records the script as executable, and that goes back where it can be read");
    assert!(p.is_exec("gone.sh") && !p.is_exec("gone.txt"), "a file that is made new has what git recorded for it");
    assert_eq!(p.read("secrets.json"), "{}\n");
}

#[test]
fn a_file_over_the_limit_is_left_out_with_a_note_and_undo_does_not_touch_it() {
    let Some(p) = Project::new("left") else { return };
    p.write("small.txt", "s\n");
    p.write("grows.txt", "tiny\n");
    p.commit_all("base");
    let limits = Limits { max_file: 100, ..Limits::default() };
    let start = snapshot_with(&p.dir, "s", "1-start", &limits).unwrap();
    assert!(start.left_out.is_empty());
    p.write("grows.txt", &"g".repeat(500));
    p.write("big_new.txt", &"b".repeat(500));
    p.write("small.txt", "edited\n");
    let end = snapshot_with(&p.dir, "s", "1-end", &limits).unwrap();
    let mut left = end.left_out.clone();
    left.sort();
    assert_eq!(left, ["big_new.txt", "grows.txt"]);
    assert_eq!(p.paths_of(&end.commit), ["small.txt"], "neither is in the tree, the tracked one is not kept at its old size either");
    // The note is in the commit, and `list` reads it back.
    let mut listed = list(&p.dir, "s").unwrap()[1].left_out.clone();
    listed.sort();
    assert_eq!(listed, left);
    // The file the agent made large has no version to go back to; it is said and it stays.
    let report = undo_with(&p.dir, &start, &end, &[], true, &limits).unwrap();
    assert_eq!(report.restored, ["small.txt"]);
    assert_eq!(report.skipped, [Skipped { path: "grows.txt".into(), why: Why::LeftOut }]);
    assert_eq!(p.read("grows.txt").len(), 500);
    assert_eq!(p.read("big_new.txt").len(), 500);
    assert!(why_off(&p.dir).is_none(), "a file that is left out is not a project that is refused");
}

/// b724: a project that is the person's home has the home folders of the agents in it. A plan that Claude Code's Plan mode writes there, a session
/// it keeps, a setting it changes, is not the person's change: no checkpoint takes it, so a turn never has it among its changes and its undo never
/// puts it back or takes it away; the person's own files of the same turn are kept and undone as always.
#[test]
fn an_agents_own_folder_in_the_project_is_not_kept_and_is_never_a_change_of_the_turn() {
    let Some(p) = Project::new("own-folder") else { return };
    let _home = crate::procinfo::pin_home_in_test(p.dir.clone());
    p.write("work.txt", "w\n");
    p.write(".claude/settings.json", "{}\n");
    p.write(".claudette/notes.txt", "n\n");
    p.commit_all("base");
    let start = p.snap("s", "1-start");
    p.write("work.txt", "edited\n");
    p.write(".claude/plans/quiet-fox.md", "# plan\n");
    p.write(".claude/settings.json", "{\"edited\": true}\n");
    p.write(".claudette/notes.txt", "edited\n");
    p.write(".codex/sessions/2026/x.jsonl", "{}\n");
    let end = p.snap("s", "1-end");
    assert_eq!(p.changes(&start, &end), ["M .claudette/notes.txt", "M work.txt"], "the person's files of the turn, and nothing of the agents' folders");
    let kept = p.paths_of(&end.commit);
    assert!(!kept.iter().any(|path| path.starts_with(".claude/plans") || path.starts_with(".codex")), "the plan and the session are not in the tree: {kept:?}");
    assert!(end.left_out.is_empty() && end.notes.is_empty(), "and they are not told as left out, they are not the person's to look for");
    let report = undo(&p.dir, &start, &end, &[]).unwrap();
    assert_eq!(report.restored, [".claudette/notes.txt", "work.txt"]);
    assert_eq!(p.read("work.txt"), "w\n");
    assert_eq!(p.read(".claude/plans/quiet-fox.md"), "# plan\n", "the plan is where the agent put it");
    assert_eq!(p.read(".claude/settings.json"), "{\"edited\": true}\n", "and what the agent changed in its own folder is its own");
    assert!(p.exists(".codex/sessions/2026/x.jsonl"));
}

/// The same project when it is not the home: no folder of an agent is in it, so no pathspec is added and the snapshot is what it was.
#[test]
fn a_project_that_is_not_the_home_has_a_dot_claude_folder_of_its_own_that_is_kept() {
    let Some(p) = Project::new("own-folder-project") else { return };
    let home = p.base.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let _home = crate::procinfo::pin_home_in_test(home);
    p.write("work.txt", "w\n");
    p.commit_all("base");
    let start = p.snap("s", "1-start");
    p.write(".claude/settings.json", "{}\n");
    p.write(".claude/commands/review.md", "review\n");
    let end = p.snap("s", "1-end");
    assert_eq!(p.changes(&start, &end), ["A .claude/commands/review.md", "A .claude/settings.json"], "a `.claude` in the project is the person's own");
}

// Stays on Unix: the file is made unreadable with the mode `0o000`, which a Windows has not.
#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_read_is_noted_and_the_rest_is_kept() {
    let Some(p) = Project::new("unreadable") else { return };
    p.write("ok.txt", "ok\n");
    p.write("secret.txt", "s\n");
    std::fs::set_permissions(p.path("secret.txt"), std::fs::Permissions::from_mode(0o000)).unwrap();
    let readable = std::fs::File::open(p.path("secret.txt")).is_ok(); // a program that is root reads it anyway
    let made = p.snap("s", "manual");
    let paths = p.paths_of(&made.commit);
    assert!(paths.contains(&"ok.txt".to_string()), "{paths:?}");
    if !readable {
        assert!(!paths.contains(&"secret.txt".to_string()));
        assert!(made.notes.iter().any(|note| note.contains("secret.txt")), "{:?}", made.notes);
        assert_eq!(list(&p.dir, "s").unwrap()[0].notes, made.notes, "the note is in the commit");
    }
    std::fs::set_permissions(p.path("secret.txt"), std::fs::Permissions::from_mode(0o644)).unwrap();
}

// ---- writing safely ---------------------------------------------------------------------------------------------

#[test]
fn a_path_that_could_leave_the_project_or_touch_git_is_never_written() {
    for bad in ["", "/etc/passwd", "../x", "a/../b", "./a", "a/./b", "a//b", ".git/config", ".GIT/hooks/pre-commit", "a/.git/x", "a\0b", "a/"] {
        assert_eq!(safe_path(bad), None, "{bad:?}");
    }
    for good in ["a", "src/lib.rs", "a b/c d.txt", "ü/ñ.txt", ".github/workflows/ci.yml", ".gitignore", "x.git", "a/b/c"] {
        assert_eq!(safe_path(good), Some(PathBuf::from(good)), "{good:?}");
    }
}

/// A tree from a Unix may have names that Windows reads as others, and none of them is written: a backslash is a separator, a colon begins
/// a stream, the dots and spaces at the end of a name are dropped (`.git.` is `.git`), and `GIT~1` is the short name of `.git`. The folders
/// of a path that is written are the ones that the tree names.
#[cfg(windows)]
#[test]
fn a_name_that_windows_would_read_as_another_is_never_written() {
    for bad in ["a\\b", "C:x", "a:b", "a/b:stream", ".git.", ".git ", "a/.git./x", "GIT~1/config", "git~1", "x/GIT~1/y", "a."] {
        assert_eq!(safe_path(bad), None, "{bad:?}");
    }
    assert_eq!(safe_path("a/b.c"), Some(PathBuf::from("a").join("b.c")));
    assert_eq!(safe_path("src/a b/c.rs").unwrap().components().count(), 3, "a path of three names is three folders and files");
}

// Stays on Unix: what is tested is a symbolic link on the way and in the place of a file, and the executable bit of what is written; a Windows makes no link without the right to.
#[cfg(unix)]
#[test]
fn a_link_on_the_way_is_not_followed_and_a_link_in_the_place_is_replaced_not_written_through() {
    use crate::os_fs::symlink;
    let base = scratch("links");
    let (top, outside) = (base.join("top"), base.join("outside"));
    std::fs::create_dir_all(&top).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("secret"), "secret").unwrap();
    // A link that is a folder on the way: nothing is made behind it, nothing is taken from it.
    symlink(&outside, top.join("link")).unwrap();
    assert!(!way_is_plain(&top, Path::new("link/x.txt"), true).unwrap());
    assert!(!outside.join("x.txt").exists());
    // Folders that are not there are made, one by one, when it is asked for, and not otherwise.
    assert!(!way_is_plain(&top, Path::new("zz/y.txt"), false).unwrap());
    assert!(!top.join("zz").exists());
    assert!(way_is_plain(&top, Path::new("a/b/c.txt"), true).unwrap() && top.join("a/b").is_dir());
    // A link that is the file: it is replaced, and what it pointed at is as it was.
    symlink(outside.join("secret"), top.join("l")).unwrap();
    put(&top, Path::new("l"), 0o100644, b"new").unwrap();
    assert!(std::fs::symlink_metadata(top.join("l")).unwrap().is_file());
    assert_eq!(std::fs::read_to_string(top.join("l")).unwrap(), "new");
    assert_eq!(std::fs::read_to_string(outside.join("secret")).unwrap(), "secret");
    // Taking away a link takes the link.
    symlink(outside.join("secret"), top.join("l2")).unwrap();
    take_away(&top, Path::new("l2")).unwrap();
    assert!(std::fs::symlink_metadata(top.join("l2")).is_err() && outside.join("secret").exists());
    // A folder where a file was is not written over or taken away.
    std::fs::create_dir(top.join("d")).unwrap();
    assert!(put(&top, Path::new("d"), 0o100644, b"x").is_err());
    assert!(take_away(&top, Path::new("d")).is_err());
    // What a link and an executable are, as entries; and no half-written file is left behind.
    put(&top, Path::new("s"), 0o120000, b"target").unwrap();
    assert_eq!(std::fs::read_link(top.join("s")).unwrap(), Path::new("target"));
    put(&top, Path::new("a/b/x.sh"), 0o100755, b"#!/bin/sh\n").unwrap();
    assert!(std::fs::metadata(top.join("a/b/x.sh")).unwrap().permissions().mode() & 0o111 != 0);
    assert!(std::fs::read_dir(top.join("a/b")).unwrap().flatten().all(|entry| !entry.file_name().to_string_lossy().starts_with(".cursio-undo")));
    // Taking away a file takes with it the folders that it leaves empty, and stops at the first that is not empty.
    take_away(&top, Path::new("a/b/x.sh")).unwrap();
    assert!(!top.join("a").exists(), "a/b and a were only there for it");
    std::fs::create_dir_all(top.join("a/m/n")).unwrap();
    std::fs::write(top.join("a/keep"), "k").unwrap();
    std::fs::write(top.join("a/m/n/f"), "f").unwrap();
    take_away(&top, Path::new("a/m/n/f")).unwrap();
    assert!(!top.join("a/m").exists() && top.join("a/keep").exists() && top.is_dir());
    take_away(&top, Path::new("a/nothing-here")).unwrap();
    let _ = std::fs::remove_dir_all(&base);
}

// ---- keeping them down ------------------------------------------------------------------------------------------

#[test]
fn prune_keeps_the_last_turns_and_what_is_recent_and_removes_the_rest_politely() {
    let Some(p) = Project::new("prune") else { return };
    p.write("a.txt", "0\n");
    p.commit_all("base");
    p.snap("s", "manual");
    for turn in 1..=5 {
        on_turn_start("s", &p.dir).unwrap().unwrap();
        p.write("a.txt", &format!("{turn}\n"));
        on_turn_end("s", &p.dir).unwrap().unwrap();
    }
    let all = list(&p.dir, "s").unwrap();
    assert_eq!(all.len(), 11);
    let by_label = |label: &str| all.iter().find(|one| one.label == label).unwrap().clone();
    let policy = Policy { keep_turns: 2, keep_days: 7 };
    let limits = Limits::default();
    // Everything is under a week old, so the count does not matter yet: even none of the turns is kept by it alone.
    let recent = prune_at(&p.dir, &Policy { keep_turns: 0, keep_days: 7 }, now(), &limits).unwrap();
    assert_eq!((recent.removed, recent.kept, recent.scopes), (0, 11, 1));
    // Eight days on, the last two turns are kept (a turn whole: its start and its end) and the rest goes, a manual one too.
    let (planned, doomed) = prune_plan(&Repo::open(&p.dir, &limits).unwrap(), &policy, now() + 8 * 86_400).unwrap();
    assert_eq!((planned.removed, planned.kept), (7, 4));
    assert_eq!(doomed.len(), 7);
    let dry = prune_plan_of(&p.dir, &policy).unwrap();
    assert_eq!((dry.removed, dry.kept), (0, 11), "a plan of today removes nothing");
    let pruned = prune_at(&p.dir, &policy, now() + 8 * 86_400, &limits).unwrap();
    assert_eq!((pruned.removed, pruned.kept), (7, 4));
    let left: Vec<String> = list(&p.dir, "s").unwrap().into_iter().map(|one| one.label).collect();
    assert_eq!(left, ["4-start", "4-end", "5-start", "5-end"]);
    // What is kept still reads, the repository is sound, and what was removed is not taken from git at once.
    for label in ["4-start", "5-end"] {
        assert!(p.ok(&["cat-file", "-e", &by_label(label).commit]), "{label}");
    }
    assert!(p.ok(&["fsck", "--connectivity-only", "--no-dangling"]));
    assert!(p.ok(&["cat-file", "-e", &by_label("1-start").commit]), "unreachable, but young: gc leaves it to the usual expiry");
    // The numbers are not used again, and a scope with nothing left is no scope.
    assert_eq!(p.snap("s", "manual").n, 12);
    let nothing = prune_at(&p.dir, &Policy { keep_turns: 0, keep_days: 0 }, now() + 30 * 86_400, &limits).unwrap();
    assert_eq!(nothing.kept, 0);
    assert!(scopes(&p.dir).unwrap().is_empty());
}

#[test]
fn a_turn_that_ends_tidies_a_scope_that_has_grown_to_more_than_twice_what_is_kept() {
    let Some(p) = Project::new("tidy") else { return };
    p.write("a.txt", "0\n");
    for turn in 1..=6 {
        p.snap("s", &format!("{turn}-start"));
        p.write("a.txt", &format!("{turn}\n"));
        p.snap("s", &format!("{turn}-end"));
    }
    let repo = Repo::open(&p.dir, &Limits::default()).unwrap();
    let policy = Policy { keep_turns: 3, keep_days: 7 };
    let later = now() + 8 * 86_400;
    // Six turns are not more than twice three: nothing is looked at.
    tidy(&repo, &policy, 6, later);
    assert_eq!(list(&p.dir, "s").unwrap().len(), 12);
    // Seven are: what is old and past the last three goes, a turn whole.
    tidy(&repo, &policy, 7, later);
    let left: Vec<String> = list(&p.dir, "s").unwrap().into_iter().map(|one| one.label).collect();
    assert_eq!(left, ["4-start", "4-end", "5-start", "5-end", "6-start", "6-end"]);
    // What is under a week old stays, however many there are.
    tidy(&repo, &policy, 100, now());
    assert_eq!(list(&p.dir, "s").unwrap().len(), 6);
    // And the end of a turn still makes its checkpoint where there is nothing to tidy.
    p.snap("s", "7-start");
    assert_eq!(on_turn_end("s", &p.dir).unwrap().unwrap().label, "7-end");
}

#[test]
fn a_project_that_is_too_big_gets_no_checkpoint_and_says_why_once() {
    let Some(p) = Project::new("big") else { return };
    for i in 0..8 {
        p.write(&format!("f{i}.txt"), "x\n");
    }
    let few = Limits { max_files: 5, ..Limits::default() };
    match snapshot_with(&p.dir, "s", "1-start", &few) {
        // The walk ends at the first name past the limit (fix430): the eight files are not all counted, the sixth is the one that told.
        Err(Error::TooBig { files, what, .. }) => assert_eq!((files, what.as_str()), (6, "more than 5 files")),
        other => panic!("{other:?}"),
    }
    assert!(list(&p.dir, "s").unwrap().is_empty(), "nothing was made");
    // By a turn it is said the first time, and quietly after, without the project being walked again.
    assert!(matches!(on_turn_start_with("s", &p.dir, &few), Err(Error::TooBig { .. })));
    assert_eq!(on_turn_start_with("s", &p.dir, &few).unwrap(), None);
    assert_eq!(on_turn_end_with("s", &p.dir, &few).unwrap(), None);
    assert_eq!(why_off(&p.dir).as_deref(), Some("more than 5 files"));
    // A note that is old, for the same reason, is looked at again and not said again.
    let note = refused(&Repo::open(&p.dir, &few).unwrap());
    std::fs::write(&note, format!("{}\nmore than 5 files\n", now() - 7200)).unwrap();
    assert_eq!(on_turn_start_with("s", &p.dir, &few).unwrap(), None);
    assert!(std::fs::read_to_string(&note).unwrap().split('\n').next().unwrap().parse::<i64>().unwrap() > now() - 60, "it is dated again");
    // Another reason is said. And when the project is small enough again, the checkpoint is made and the note goes.
    std::fs::write(&note, format!("{}\nmore than 3 files\n", now() - 7200)).unwrap();
    assert!(matches!(on_turn_start_with("s", &p.dir, &few), Err(Error::TooBig { .. })));
    std::fs::write(&note, format!("{}\nmore than 5 files\n", now() - 7200)).unwrap();
    let made = on_turn_start_with("s", &p.dir, &Limits::default()).unwrap().unwrap();
    assert_eq!(made.label, "1-start");
    assert!(why_off(&p.dir).is_none());
    // What was said under other limits is not the word of these, however fresh: limits that were raised are looked at at once.
    std::fs::write(&note, format!("{}\nmore than 5 files\n", now())).unwrap();
    let six = Limits { max_files: 6, ..Limits::default() };
    assert!(matches!(on_turn_end_with("s", &p.dir, &six), Err(Error::TooBig { .. })));
    let ended = on_turn_end_with("s", &p.dir, &Limits::default()).unwrap().unwrap();
    assert_eq!(ended.label, "1-end");
    assert!(why_off(&p.dir).is_none(), "the note goes with the first checkpoint that is made");
    // The other limit is the size of what is in it.
    let small = Limits { max_bytes: 10, ..Limits::default() };
    match snapshot_with(&p.dir, "s", "manual", &small) {
        Err(Error::TooBig { bytes, files, .. }) => assert_eq!((bytes, files), (16, 8)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_checkpoint_of_five_thousand_files_takes_a_moment() {
    let Some(p) = Project::new("five") else { return };
    for dir in 0..50 {
        for file in 0..100 {
            p.write(&format!("d{dir:02}/f{file:03}.txt"), &format!("file {dir} {file}\n"));
        }
    }
    p.commit_all("5,000 files");
    let time = |label: &str| {
        let started = Instant::now();
        let made = p.snap("s", label);
        (made, started.elapsed())
    };
    let (first, first_took) = time("1-start");
    for file in 0..20 {
        p.write(&format!("d00/f{file:03}.txt"), "changed\n");
    }
    p.write("new.txt", "new\n");
    let (second, second_took) = time("1-end");
    let (_, third_took) = time("manual");
    println!("snapshot of 5,000 files: first {first_took:?}, 21 files changed {second_took:?}, nothing changed {third_took:?}");
    // b2715: what it pins is that a snapshot is made with a handful of calls and not one for each file (5,000 of them take minutes on any machine); the three took about five seconds each on a Windows laptop that
    // had other runs to carry, so the bound there is three times the Mac's.
    let most = crate::testkit::slack_for(Duration::from_secs(if cfg!(windows) { 60 } else { 20 }));
    for took in [first_took, second_took, third_took] {
        assert!(took < most, "{took:?}");
    }
    assert_eq!(turn_diff(&p.dir, &first.commit, &second.commit).unwrap().len(), 21);
}

// ---- words, and what git tells ----------------------------------------------------------------------------------

#[test]
fn scopes_and_labels_are_plain_words() {
    for good in ["pane-3", "session-0b1c-22", "3-start", "a.b_c", "x"] {
        assert!(is_word(good), "{good}");
    }
    let long = "x".repeat(65);
    for bad in ["", "a/b", "../x", "x y", ".hidden", "-x", "a..b", "x.lock", "x.", "tab\t", "new\nline", long.as_str()] {
        assert!(!is_word(bad), "{bad:?}");
    }
    let Some(p) = Project::new("words") else { return };
    p.write("a.txt", "a\n");
    assert_eq!(snapshot(&p.dir, "a/b", "manual"), Err(Error::BadName("a/b".to_string())));
    assert_eq!(snapshot(&p.dir, "s", "x y"), Err(Error::BadName("x y".to_string())));
    assert_eq!(on_turn_start("../x", &p.dir), Err(Error::BadName("../x".to_string())));
    assert!(matches!(list(&p.dir, "a b"), Err(Error::BadName(_))));
    assert!(is_id("0123abcdef") && !is_id("--output=x") && !is_id("abc") && !is_id("xyz1234"));
}

#[test]
fn what_is_not_a_project_is_said_and_not_a_panic() {
    let dir = scratch("nowhere");
    assert!(matches!(Repo::open(&dir, &Limits::default()), Err(Error::NotARepo(_))));
    assert!(matches!(snapshot(&dir.join("not-there"), "s", "manual"), Err(Error::NotARepo(_))));
    let Some(p) = Project::new("bare") else { return };
    p.run(&["init", "-q", "--bare", p.base.join("bare.git").to_str().unwrap()]);
    assert!(matches!(snapshot(&p.base.join("bare.git"), "s", "manual"), Err(Error::NotARepo(_))));
    assert!(matches!(turn_diff(&p.dir, "0123abcd", "0123abce"), Err(Error::Git(_)) | Err(Error::Missing(_))));
    assert!(matches!(turn_diff(&p.dir, "--output=x", "abcd"), Err(Error::Missing(_))));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_raw_diff_of_git_is_read_with_renames_types_odd_names_and_modes() {
    let raw = b":100644 100755 aaaa111 aaaa111 M\0mode.sh\0\
:000000 100644 0000000 cccc333 A\0new file.txt\0\
:100644 000000 dddd444 0000000 D\0gone\nline.txt\0\
:100644 100644 eeee555 ffff666 R087\0old name.rs\0new name.rs\0\
:100644 120000 1111aaa 2222bbb T\0link\0\
:100644 100644 aaaa111 bbbb222 M\0bad\xff.txt\0";
    let changes = parse_raw(raw);
    assert_eq!(changes.len(), 6);
    assert!(changes[0].mode_only() && changes[0].kind == ChangeKind::Modified);
    assert_eq!((changes[1].kind, changes[1].old.clone(), changes[1].new.as_ref().map(|new| new.mode)), (ChangeKind::Added, None, Some(0o100644)));
    assert_eq!((changes[2].kind, changes[2].path.as_str(), changes[2].new.clone()), (ChangeKind::Deleted, "gone\nline.txt", None));
    assert_eq!((changes[3].kind, changes[3].from.as_deref(), changes[3].path.as_str()), (ChangeKind::Renamed, Some("old name.rs"), "new name.rs"));
    assert_eq!((changes[4].kind, changes[4].old_mode(), changes[4].new_mode()), (ChangeKind::TypeChanged, Some(0o100644), Some(0o120000)));
    assert!(changes[..5].iter().all(|change| change.utf8) && !changes[5].utf8);
    assert!(parse_raw(b"").is_empty() && parse_raw(b"nonsense\0x\0").is_empty());
    assert_eq!(ChangeKind::Renamed.letter(), 'R');
}

#[test]
fn a_label_says_which_turn_and_which_end_of_it() {
    assert_eq!(label_parts("3-start"), (Some(3), Kind::Start));
    assert_eq!(label_parts("12-end"), (Some(12), Kind::End));
    assert_eq!(label_parts("3-before-undo"), (Some(3), Kind::BeforeUndo));
    assert_eq!(label_parts("3-after-undo"), (Some(3), Kind::AfterUndo));
    for other in ["manual", "x-start", "3-middle", "3", "-start"] {
        assert_eq!(label_parts(other), (None, Kind::Other), "{other}");
    }
    assert_eq!(scope_of_pane(12), "pane-12");
    assert!(is_word(&scope_of_pane(u32::MAX)));
}

#[test]
fn the_list_of_git_is_read_with_notes_and_what_is_not_ours_is_passed_by() {
    let text = "refs/cursio/checkpoints/pane-1/2\u{1f}bbbb\u{1f}tttt\u{1f}200\u{1f}cursio checkpoint pane-1 1-end\n\nleft-out: big.bin\nnote: not read: x\n\u{1e}\n\
refs/cursio/checkpoints/pane-1/1\u{1f}aaaa\u{1f}tttt\u{1f}100\u{1f}cursio checkpoint pane-1 1-start\n\u{1e}\n\
refs/cursio/checkpoints/pane-1/3\u{1f}cccc\u{1f}tttt\u{1f}300\u{1f}somebody else's commit message\n\u{1e}\n\
refs/cursio/checkpoints/pane-1/x\u{1f}dddd\u{1f}tttt\u{1f}400\u{1f}cursio checkpoint pane-1 manual\n\u{1e}\n";
    let found = parse_list(text);
    assert_eq!(found.iter().map(|one| (one.n, one.label.as_str(), one.at)).collect::<Vec<_>>(), [(1, "1-start", 100), (2, "1-end", 200)]);
    assert_eq!((found[1].left_out.clone(), found[1].notes.clone()), (vec!["big.bin".to_string()], vec!["not read: x".to_string()]));
    assert_eq!(found[0].short(), "aaaa");
    assert_eq!(turns_of(&found).len(), 1);
    assert!(parse_list("").is_empty());
}

// ---- the hook, and the command line -----------------------------------------------------------------------------

#[test]
fn a_hook_makes_a_checkpoint_only_when_the_config_says_so() {
    let Some(p) = Project::new("hook") else { return };
    for name in ["a.txt", "b.txt", "c.txt"] {
        p.write(name, "base\n");
    }
    p.commit_all("base");
    let root = p.dir.to_str().unwrap();
    let wait = Duration::from_secs(60);
    // Off, as it is unless asked: nothing is made and the project is not read.
    assert!(hook_with(&Config::default(), 7, Some(root), Edge::Start, wait).is_none());
    assert!(Config::default().checkpoints_in_chats() && !Config::default().checkpoints_in_hooks());
    assert!(scopes(&p.dir).unwrap().is_empty());
    let on = Config::parse("checkpoints = true").unwrap();
    let start = hook_with(&on, 7, Some(root), Edge::Start, wait).unwrap().unwrap().unwrap();
    assert_eq!((start.scope.as_str(), start.label.as_str()), ("pane-7", "1-start"));
    p.write("a.txt", "agent\n");
    let end = hook_with(&on, 7, Some(root), Edge::End, wait).unwrap().unwrap().unwrap();
    assert_eq!(end.label, "1-end");
    assert_eq!(p.changes(&start, &end), ["M a.txt"]);
    // A second stop makes nothing; another pane counts its own turns; a folder that is no project is said.
    assert!(matches!(hook_with(&on, 7, Some(root), Edge::End, wait), Some(Ok(None))));
    let other = hook_with(&on, 8, Some(root), Edge::Start, wait).unwrap().unwrap().unwrap();
    assert_eq!((other.scope.as_str(), other.label.as_str()), ("pane-8", "1-start"));
    let nowhere = p.base.join("not-there");
    assert!(matches!(hook_with(&on, 7, nowhere.to_str(), Edge::Start, wait), Some(Err(Error::NotARepo(_)))));
    // The limits are the config's.
    let tiny = Config::parse("checkpoints = true\ncheckpoints_max_files = 2").unwrap();
    assert_eq!(Limits::from_config(&tiny).max_files, 2);
    // What the config leaves out is the default, but for what a snapshot that comes late becomes: that is what the system does with it (`Late::on`).
    assert_eq!(Limits::from_config(&Config::default()), Limits { late: Late::on(cfg!(windows)), ..Limits::default() });
    assert_eq!(Limits::from_config(&Config::parse("checkpoints_max_mib = 3").unwrap()).max_bytes, 3 << 20);
    assert!(matches!(hook_with(&tiny, 9, Some(root), Edge::Start, wait), Some(Err(Error::TooBig { .. }))));
}

/// The folder that the hook process of `a_pane_hook_whose_snapshot_is_later_than_its_wait...` is to make a checkpoint of; it is given to the process that this test is run again as.
const LATE_HOOK_FOLDER: &str = "CURSIO_TEST_LATE_HOOK";

/// The process of a hook, for the test below: it is the pane's hook at a turn's start with a wait that is shorter than its snapshot, and it ends as `cursio hook` does when it has told what
/// it has to tell (`hooks::run` returns and the process is over, whatever its threads are doing). Where `LATE_HOOK_FOLDER` is not given, as in a run of the suite, it is nothing.
#[test]
fn the_process_of_a_pane_hook_that_does_not_wait_for_its_snapshot() {
    let Some(folder) = std::env::var_os(LATE_HOOK_FOLDER) else { return };
    let on = Config::parse("checkpoints = true").unwrap();
    let heard = hook_with(&on, 7, folder.to_str(), Edge::Start, Duration::from_millis(300));
    println!("HOOK HEARD {}", if heard.is_some() { "its snapshot" } else { "nothing" });
    std::process::exit(0);
}

/// What becomes of a snapshot that a pane hook did not have in its wait (`HOOK_WAIT`, which an agent's own limit of three to five seconds for a hook leaves no more of): on every system, a
/// Windows PC's `Late::Kept` too, which is for the Thread's engine, a process that goes on. The hook goes on without it (it hears nothing), the process ends, and the snapshot that was being made
/// ends with it: the turn has no start, so its end has no turn to end, no row and no Undo All, and the turn after it is the first one, as if the hook had not been there. A mend that keeps the
/// snapshot needs a process that goes on to make it (the pane's server, which the hook already tells), and is a choice (b2717).
#[test]
fn a_pane_hook_whose_snapshot_is_later_than_its_wait_ends_without_it_and_leaves_the_turn_with_no_start_and_the_next_turn_whole() {
    let Some(p) = Project::new("late-hook") else { return };
    p.write("a.txt", "base\n");
    p.commit_all("base");
    let began = std::time::Instant::now();
    let ran = Command::new(std::env::current_exe().expect("the test binary"))
        .args(["--exact", "checkpoint::tests::the_process_of_a_pane_hook_that_does_not_wait_for_its_snapshot", "--nocapture", "--test-threads=1"])
        .env(LATE_HOOK_FOLDER, &p.dir)
        // The snapshot waits most of a minute before it reads the folder: far more than the hook waits, and than even a busy machine takes to start the process and to end it.
        .env("CURSIO_TEST_SNAPSHOT_MS", "50000")
        .output()
        .expect("the test binary runs");
    let said = String::from_utf8_lossy(&ran.stdout).into_owned();
    assert!(ran.status.success() && said.contains("HOOK HEARD nothing"), "the hook went on without its snapshot:\n{said}\n{}", String::from_utf8_lossy(&ran.stderr));
    assert!(began.elapsed() < Duration::from_secs(45), "the process ended when the wait did, not when the snapshot would have: {:?}", began.elapsed());
    // The snapshot went with the process: nothing of the turn is in the store.
    assert!(scopes(&p.dir).unwrap().is_empty(), "no checkpoint of the turn that began");
    let (on, root, wait) = (Config::parse("checkpoints = true").unwrap(), p.dir.to_str().unwrap(), Duration::from_secs(60));
    assert!(matches!(hook_with(&on, 7, Some(root), Edge::End, wait), Some(Ok(None))), "its end has no turn to end, and says nothing of it");
    let next = hook_with(&on, 7, Some(root), Edge::Start, wait).unwrap().unwrap().unwrap();
    assert_eq!(next.label, "1-start", "the next turn is the first");
}

#[test]
fn the_command_line_reads_its_options() {
    let words = |items: &[&str]| parse_cli(&items.iter().map(|item| item.to_string()).collect::<Vec<_>>());
    let cli = words(&["3", "--scope=pane-2", "--json", "--force", "a b.txt", "--force", "c", "--keep", "9", "--days", "1", "--dry-run", "--patch", "--force-all", "--root", "/x", "--label", "mine"]).unwrap();
    assert_eq!(cli.words, ["3"]);
    assert_eq!(cli.scope.as_deref(), Some("pane-2"));
    assert_eq!(cli.force, ["a b.txt", "c"]);
    assert_eq!((cli.keep, cli.days, cli.json, cli.dry_run, cli.patch, cli.force_all), (Some(9), Some(1), true, true, true, true));
    assert_eq!((cli.root, cli.label.as_deref()), (Some(PathBuf::from("/x")), Some("mine")));
    assert!(words(&["--scope"]).unwrap_err().contains("wants a value"));
    assert!(words(&["--keep", "many"]).unwrap_err().contains("number"));
    assert!(words(&["--nonsense"]).unwrap_err().contains("not an option"));
    assert_eq!(words(&["3-end", "4-start"]).unwrap().words, ["3-end", "4-start"]);
    // The usage says what the command is, and what it is not.
    for text in ["save", "list", "diff", "undo", "prune", "refs/cursio/checkpoints", "not a checkpoint of the agent's conversation", "Exit:"] {
        assert!(USAGE.contains(text), "{text}");
    }
    assert_eq!(command(&["--help".to_string()]), 0);
    assert_eq!(command(&[]), 2);
    assert_eq!(command(&["nonsense".to_string()]), 2);
    assert_eq!(command(&["list".to_string(), "--nonsense".to_string()]), 2);
    assert_eq!(command(&["save".to_string(), "--scope".to_string(), "a/b".to_string()]), 2);
}

#[test]
fn how_long_ago_and_how_big_are_said_as_a_person_would() {
    assert_eq!(ago(now()), "just now");
    assert_eq!(ago(now() - 600), "10m ago");
    assert_eq!(ago(now() - 7200), "2h ago");
    assert_eq!(ago(now() - 3 * 86_400), "3d ago");
    assert_eq!(ago(now() + 1000), "just now");
    assert_eq!(size_words(0), "0 B");
    assert_eq!(size_words(1536), "1.5 KiB");
    assert_eq!(size_words(2 << 30), "2.0 GiB");
    assert!(Error::TooBig { what: "more than 5 files".into(), files: 8, bytes: 16 }.to_string().contains("8 files, 16 B"));
}

#[test]
fn git_started_by_a_checkpoint_does_not_receive_the_chat_key() {
    let git = Git::new(Path::new("."), Duration::from_secs(5));
    let cmd = git.command(Path::new("git"), &["status"], false);
    let removed = cmd
        .get_envs()
        .any(|(name, value)| name == OsStr::new(crate::chat::PANE_VARIABLE) && value.is_none());
    assert!(removed, "the chat key of the pane must not reach git or its filter/fsmonitor children");
}

// ---- shadow store (folders with no git) -------------------------------------------------------------------------

#[test]
fn a_folder_with_no_git_keeps_a_turns_copy_and_undoes_it() {
    let Some(p) = Project::folder("no-git") else { return };
    p.write("keep.txt", "keep\n");
    p.write("edit.txt", "before\n");
    p.write("gone.txt", "was here\n");

    let start = on_turn_start("pane-1", &p.dir).unwrap().unwrap();
    p.write("edit.txt", "after\n");
    p.remove("gone.txt");
    p.write("made.txt", "agent\n");
    let end = on_turn_end("pane-1", &p.dir).unwrap().unwrap();

    assert_eq!(p.changes(&start, &end), ["M edit.txt", "D gone.txt", "A made.txt"]);
    let report = undo(&p.dir, &start, &end, &[]).unwrap();
    assert_eq!(report.restored, ["edit.txt", "gone.txt"]);
    assert_eq!(report.deleted, ["made.txt"]);
    assert!(report.skipped.is_empty());
    assert_eq!(p.read("edit.txt"), "before\n");
    assert_eq!(p.read("gone.txt"), "was here\n");
    assert!(!p.exists("made.txt"));
}

#[test]
fn an_undo_removes_a_file_that_the_agent_made() {
    let Some(p) = Project::folder("remove-made") else { return };
    p.write("existing.txt", "stay\n");

    let start = on_turn_start("s", &p.dir).unwrap().unwrap();
    p.write("new_file.txt", "created\n");
    p.write("nested/deep/created.rs", "fn main() {}\n");
    let end = on_turn_end("s", &p.dir).unwrap().unwrap();

    let report = undo(&p.dir, &start, &end, &[]).unwrap();
    assert_eq!(report.deleted, ["nested/deep/created.rs", "new_file.txt"]);
    assert!(report.restored.is_empty());
    assert!(!p.exists("new_file.txt"));
    assert!(!p.exists("nested/deep/created.rs"));
    assert!(!p.exists("nested"), "empty directories made by the agent are removed too");
    assert_eq!(p.read("existing.txt"), "stay\n");
}

#[test]
fn the_projects_gitignore_is_honoured_by_the_store_and_node_modules_is_left_out_with_none() {
    let Some(no_ig) = Project::folder("no-ignore") else { return };
    no_ig.write("app.js", "console.log(1);\n");
    no_ig.write("node_modules/pkg/index.js", "module.exports = {};\n");
    no_ig.write("target/debug/bin", "elf\n");
    no_ig.write(".venv/pyvenv.cfg", "home = /usr/bin\n");
    no_ig.write("__pycache__/mod.pyc", "pyc\n");
    no_ig.write("sub/foo.pyc", "pyc\n");
    no_ig.write(".DS_Store", "ds\n");
    let c1 = no_ig.snap("s", "1-start");
    let repo1 = Repo::open_or_shadow(&no_ig.dir, &Limits::default()).unwrap();
    let tree1 = repo1.git().text(&["ls-tree", "-r", "--name-only", &c1.commit]).unwrap();
    assert_eq!(tree1.lines().collect::<Vec<_>>(), ["app.js"]);

    let Some(with_ig) = Project::folder("with-ignore") else { return };
    with_ig.write(".gitignore", "secret/\n*.tmp\n");
    with_ig.write("secret/key.txt", "shh\n");
    with_ig.write("notes.tmp", "temp\n");
    with_ig.write("node_modules/a.js", "ignored by default\n");
    with_ig.write("src/main.rs", "fn main() {}\n");
    let c2 = with_ig.snap("s", "1-start");
    let repo2 = Repo::open_or_shadow(&with_ig.dir, &Limits::default()).unwrap();
    let tree2 = repo2.git().text(&["ls-tree", "-r", "--name-only", &c2.commit]).unwrap();
    assert_eq!(tree2.lines().collect::<Vec<_>>(), [".gitignore", "src/main.rs"]);
}

#[test]
fn no_git_appears_in_the_folder() {
    let Some(p) = Project::folder("no-dot-git") else { return };
    p.write("a.txt", "before\n");
    p.write("sub/b.txt", "keep\n");
    let list_entries = |dir: &Path| -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    let before = list_entries(&p.dir);
    assert!(!p.exists(".git"));

    let start = on_turn_start("s", &p.dir).unwrap().unwrap();
    assert!(!p.exists(".git"));
    assert_eq!(list_entries(&p.dir), before);

    p.write("a.txt", "after\n");
    p.write("made.txt", "temp\n");
    let end = on_turn_end("s", &p.dir).unwrap().unwrap();
    assert!(!p.exists(".git"));

    undo(&p.dir, &start, &end, &[]).unwrap();
    assert!(!p.exists(".git"));
    assert_eq!(list_entries(&p.dir), before);
}

#[test]
fn a_file_over_the_per_file_cap_is_left_out_and_said() {
    let Some(p) = Project::folder("per-file-cap") else { return };
    p.write("small.txt", "ok\n");
    p.write_bytes("huge.bin", &[b'x'; 256]);
    let limits = Limits { max_file: 100, ..Limits::default() };
    let made = snapshot_with(&p.dir, "s", "1-start", &limits).unwrap();
    assert_eq!(made.left_out, ["huge.bin"]);
    let found = list(&p.dir, "s").unwrap();
    assert_eq!(found[0].left_out, ["huge.bin"]);
    let repo = Repo::open_or_shadow(&p.dir, &limits).unwrap();
    let files = repo.git().text(&["ls-tree", "-r", "--name-only", &made.commit]).unwrap();
    assert_eq!(files.lines().collect::<Vec<_>>(), ["small.txt"]);
}

#[test]
fn a_folder_inside_a_repository_still_uses_the_repository() {
    let Some(p) = Project::new("inside-repo") else { return };
    p.write("sub/file.txt", "one\n");
    p.commit_all("init");
    let sub = p.dir.join("sub");
    let repo = Repo::open_or_shadow(&sub, &Limits::default()).unwrap();
    assert!(!repo.shadow);
    assert_eq!(repo.top, p.dir);
    assert_eq!(repo.git_dir, p.dir.join(".git"));
    assert!(!shadow_git_dir_in(&shadows_dir(), &p.dir).exists());
    assert!(!shadow_git_dir_in(&shadows_dir(), &sub).exists());

    let start = on_turn_start("s", &sub).unwrap().unwrap();
    p.write("sub/file.txt", "two\n");
    let end = on_turn_end("s", &sub).unwrap().unwrap();
    assert_eq!(p.changes(&start, &end), ["M sub/file.txt"]);
    assert!(!shadow_git_dir_in(&shadows_dir(), &p.dir).exists());
    assert!(!shadow_git_dir_in(&shadows_dir(), &sub).exists());
}

#[test]
fn two_sessions_in_one_folder_keep_their_own_turns() {
    let Some(p) = Project::folder("two-sessions") else { return };
    p.write("a.txt", "0\n");
    p.write("b.txt", "0\n");

    let a_start = on_turn_start("chat-alpha", &p.dir).unwrap().unwrap();
    p.write("a.txt", "alpha-1\n");
    let a_end = on_turn_end("chat-alpha", &p.dir).unwrap().unwrap();

    let b_start = on_turn_start("chat-beta", &p.dir).unwrap().unwrap();
    p.write("b.txt", "beta-1\n");
    let b_end = on_turn_end("chat-beta", &p.dir).unwrap().unwrap();

    assert_eq!((a_start.turn, a_end.turn), (Some(1), Some(1)));
    assert_eq!((b_start.turn, b_end.turn), (Some(1), Some(1)));
    assert_eq!(p.changes(&a_start, &a_end), ["M a.txt"]);
    assert_eq!(p.changes(&b_start, &b_end), ["M b.txt"]);

    let report = undo(&p.dir, &a_start, &a_end, &[]).unwrap();
    assert_eq!(report.restored, ["a.txt"]);
    assert_eq!(p.read("a.txt"), "0\n");
    assert_eq!(p.read("b.txt"), "beta-1\n", "the other session's file stays untouched");
}

#[test]
fn the_store_of_a_folder_that_is_gone_is_removed() {
    let Some(gone) = Project::folder("gone-folder") else { return };
    let Some(alive) = Project::folder("alive-folder") else { return };
    let shadows = gone.base.join("shadows");
    gone.write("a.txt", "1\n");
    alive.write("b.txt", "2\n");

    let gone_repo = Repo::open_or_shadow_in(&gone.dir, &shadows, &Limits::default()).unwrap();
    let alive_repo = Repo::open_or_shadow_in(&alive.dir, &shadows, &Limits::default()).unwrap();
    snapshot_in(&gone_repo, "s", "1-start").unwrap();
    snapshot_in(&alive_repo, "s", "1-start").unwrap();
    assert!(gone_repo.git_dir.is_dir());
    assert!(alive_repo.git_dir.is_dir());

    // While both folders exist, nothing is removed.
    assert_eq!(prune_shadows_in(&shadows), 0);
    assert!(gone_repo.git_dir.is_dir());

    // Once `gone.dir` is removed from disk, housekeeping removes its shadow store and keeps `alive`'s.
    std::fs::remove_dir_all(&gone.dir).unwrap();
    assert_eq!(prune_shadows_in(&shadows), 1);
    assert!(!gone_repo.git_dir.exists());
    assert!(alive_repo.git_dir.is_dir());

    // And an open Thread whose shadow store was removed under it mid-turn says so once and keeps working on the next turn.
    on_turn_start("chat-open", &alive.dir).unwrap().unwrap();
    let alive_default_shadow = shadow_git_dir_in(&shadows_dir(), &alive.dir);
    assert!(alive_default_shadow.is_dir());
    std::fs::remove_dir_all(&alive_default_shadow).unwrap();
    let interrupted = on_turn_end("chat-open", &alive.dir);
    assert!(matches!(interrupted, Err(Error::Missing(ref why)) if why.contains("removed")), "{interrupted:?}");
    let next_start = on_turn_start("chat-open", &alive.dir).unwrap().unwrap();
    alive.write("b.txt", "3\n");
    let next_end = on_turn_end("chat-open", &alive.dir).unwrap().unwrap();
    assert_eq!(alive.changes(&next_start, &next_end), ["M b.txt"]);
}

#[test]
fn the_oldest_sessions_copies_of_a_folder_are_dropped_when_the_store_passes_the_cap() {
    let s = |name: &str, at: i64, turns: &[&str]| -> (String, i64, Vec<String>) {
        (name.to_string(), at, turns.iter().map(|t| (*t).to_string()).collect())
    };
    type SessionTurns = (String, i64, Vec<String>);
    let cases: &[(Vec<SessionTurns>, usize, &[&str])] = &[
        // Under or at the cap: nothing is dropped.
        (vec![s("s1", 100, &["s1/2", "s1/1"]), s("s2", 200, &["s2/2", "s2/1"])], 4, &[]),
        (vec![s("s1", 100, &["s1/2", "s1/1"]), s("s2", 200, &["s2/2", "s2/1"])], 10, &[]),
        // Over the cap: the oldest session's copies go first.
        (
            vec![s("old", 100, &["old/2", "old/1"]), s("mid", 200, &["mid/2", "mid/1"]), s("new", 300, &["new/2", "new/1"])],
            4,
            &["old/2", "old/1"],
        ),
        // Straddling a session: the oldest session goes whole, and the oldest turn of the middle session goes next.
        (
            vec![s("old", 100, &["old/2", "old/1"]), s("mid", 200, &["mid/2", "mid/1"]), s("new", 300, &["new/2", "new/1"])],
            3,
            &["mid/1", "old/2", "old/1"],
        ),
    ];
    for (sessions, cap, expected) in cases {
        let dropped = drop_oldest_sessions(sessions, *cap);
        let exp: Vec<String> = expected.iter().map(|item| (*item).to_string()).collect();
        assert_eq!(dropped, exp, "cap={cap}");
    }
    assert_eq!(MAX_STORE_TURNS, 200);
}

// Not on Windows, where a start of git is a quarter of a second on a quiet PC and several seconds under a load (an antivirus looks at each program that starts), and
// this turn starts git ten times besides reading what it changed: a bound of a second is then the PC's to miss and not the folder's. What the turn asks of git is
// counted in `warm_turn_calls_tests`, which is the same on every machine.
#[cfg(not(windows))]
#[test]
fn a_warm_turn_of_five_thousand_files_in_a_shadow_store_takes_under_one_second() {
    let Some(p) = Project::folder("five-thousand-shadow") else { return };
    for dir in 0..50 {
        for file in 0..100 {
            p.write(&format!("d{dir:02}/f{file:03}.txt"), &format!("file {dir} {file}\n"));
        }
    }
    let cold_started = Instant::now();
    let start1 = on_turn_start("s", &p.dir).unwrap().unwrap();
    let cold_took = cold_started.elapsed();

    for file in 0..5 {
        p.write(&format!("d00/f{file:03}.txt"), "edited by agent\n");
    }
    p.write("made_by_agent.txt", "new\n");

    let warm_started = Instant::now();
    let end1 = on_turn_end("s", &p.dir).unwrap().unwrap();
    let warm_took = warm_started.elapsed();
    println!("shadow 5,000 files: cold start {cold_took:?}, warm end {warm_took:?}");
    // A quiet machine does it in a fraction of a second. Under a load (a gate that builds beside it: 16 s for the cold start, 1.7 s for
    // this) the bound that holds is the one the regression breaks: a warm turn that scans the whole folder again costs what the cold
    // start did, so it must stay well under it. The ratio does not help when what is slow is the START of each git program (a few of
    // them, the same for the cold start and the warm end: a runner that starts programs 300 ms late), so the second is also taken from
    // the slack.
    let bound = crate::testkit::slack_for(Duration::from_secs(1));
    assert!(
        warm_took < bound || warm_took * 4 < cold_took,
        "warm shadow turn took {warm_took:?} (>= {bound:?}, and not a quarter of the cold start {cold_took:?})"
    );
    assert_eq!(turn_diff(&p.dir, &start1.commit, &end1.commit).unwrap().len(), 6);
    assert!(!p.exists(".git"));
}

#[test]
fn a_path_that_an_ignore_rule_begins_or_ceases_to_cover_is_neither_deleted_nor_overwritten_by_undo() {
    for kind in ["shadow", "git"] {
        let Some(p) = (if kind == "shadow" { Project::folder("ignore-turn") } else { Project::new("ignore-turn") }) else { return };
        p.write("src/app.js", "v0\n");
        p.write("out/bundle.js", "v1\n");
        p.write("sub/cache.tmp", "c1\n");

        // Turn 1: the agent edits src/app.js and adds .gitignore (and sub/.gitignore) covering out/ and *.tmp,
        // while out/bundle.js and sub/cache.tmp stay on disk untouched.
        let s1 = on_turn_start("s", &p.dir).unwrap().unwrap();
        p.write("src/app.js", "v1\n");
        p.write(".gitignore", "out/\n");
        p.write("sub/.gitignore", "*.tmp\n");
        let e1 = on_turn_end("s", &p.dir).unwrap().unwrap();

        // 1. Neither out/bundle.js nor sub/cache.tmp was deleted by Turn 1.
        assert_eq!(
            p.changes(&s1, &e1),
            ["A .gitignore", "M src/app.js", "A sub/.gitignore"],
            "{kind}: newly-ignored files still on disk must not appear as deleted in turn_diff"
        );

        // 2. The person edits out/bundle.js after Turn 1; Undo of Turn 1 restores src/app.js and removes .gitignore,
        //    and leaves out/bundle.js at v2 without overwriting it.
        p.write("out/bundle.js", "v2-by-hand\n");
        let r1 = undo(&p.dir, &s1, &e1, &[]).unwrap();
        assert_eq!(r1.restored, ["src/app.js"], "{kind}");
        assert_eq!(r1.deleted, [".gitignore", "sub/.gitignore"], "{kind}");
        assert!(r1.skipped.is_empty(), "{kind}: {:?}", r1.skipped);
        assert_eq!(p.read("src/app.js"), "v0\n", "{kind}");
        assert_eq!(p.read("out/bundle.js"), "v2-by-hand\n", "{kind}: hand-edited newly-ignored file must not be overwritten with v1");
        assert!(!p.exists(".gitignore"), "{kind}");

        // 3. Undoing in the reverse direction (from e1 back to s1, where e1 is the start tree that ignored out/bundle.js
        //    and s1 is the end tree that had out/bundle.js at v1, while out/bundle.js on disk is now v2-by-hand):
        //    undo compares the current content (v2-by-hand) against s1 (v1) and reports Why::Changed unless forced.
        let rev = undo(&p.dir, &e1, &s1, &[]).unwrap();
        assert_eq!(rev.restored, [".gitignore", "src/app.js", "sub/.gitignore"], "{kind}");
        assert_eq!(rev.conflicts(), ["out/bundle.js"], "{kind}: reverse undo detects that out/bundle.js differs from s1");
        assert_eq!(p.read("out/bundle.js"), "v2-by-hand\n", "{kind}: unforced reverse undo leaves out/bundle.js alone");

        //    And when out/bundle.js was at v1 in s_del, deleted during the turn (absent in e_del), and after the turn
        //    .gitignore was added covering out/ AND out/bundle.js was recreated with v2-by-hand (`end.tree` has None
        //    and `current` has None because it is now ignored, while `start.tree` had v1): undo still compares the
        //    current disk content with start and reports Why::Changed unless forced.
        p.remove(".gitignore");
        p.remove("sub/.gitignore");
        p.write("out/bundle.js", "v1\n");
        let s_del = on_turn_start("s", &p.dir).unwrap().unwrap();
        p.remove("out/bundle.js");
        let e_del = on_turn_end("s", &p.dir).unwrap().unwrap();
        p.write(".gitignore", "out/\n");
        p.write("out/bundle.js", "v2-by-hand\n");
        let r_del = undo(&p.dir, &s_del, &e_del, &[]).unwrap();
        assert_eq!(r_del.conflicts(), ["out/bundle.js"], "{kind}: undo must not overwrite recreated ignored file that differs from start");
        assert_eq!(p.read("out/bundle.js"), "v2-by-hand\n", "{kind}");
        let forced = undo(&p.dir, &s_del, &e_del, &["out/bundle.js".to_string()]).unwrap();
        assert_eq!(forced.restored, ["out/bundle.js"], "{kind}");
        assert_eq!(p.read("out/bundle.js"), "v1\n", "{kind}: force list still overrides the conflict");

        // 4. A turn that adds a file which an existing rule ignores: it was never tracked and stays left alone.
        //    (Right now .gitignore has out/ and sub/.gitignore has *.tmp from `rev`.)
        let s2 = on_turn_start("s", &p.dir).unwrap().unwrap();
        p.write("out/extra.js", "ignored-new\n");
        p.write("src/app.js", "v2\n");
        let e2 = on_turn_end("s", &p.dir).unwrap().unwrap();
        assert_eq!(p.changes(&s2, &e2), ["M src/app.js"], "{kind}: file added under existing ignore rule is not in turn_diff");
        let r2 = undo(&p.dir, &s2, &e2, &[]).unwrap();
        assert_eq!(r2.restored, ["src/app.js"], "{kind}");
        assert!(r2.deleted.is_empty(), "{kind}");
        assert_eq!(p.read("out/extra.js"), "ignored-new\n", "{kind}: ignored file stays untouched");

        // 5. A rule removed during a turn: un-ignoring out/ brings out/bundle.js and out/extra.js into the end tree,
        //    and if the person edits out/extra.js after the turn, undo leaves the person's edit alone.
        let s3 = on_turn_start("s", &p.dir).unwrap().unwrap();
        p.remove(".gitignore");
        let e3 = on_turn_end("s", &p.dir).unwrap().unwrap();
        assert_eq!(
            p.changes(&s3, &e3),
            ["D .gitignore", "A out/bundle.js", "A out/extra.js"],
            "{kind}: removing .gitignore brings the previously ignored files into the turn"
        );
        p.write("out/extra.js", "edited-after-unignore\n");
        let r3 = undo(&p.dir, &s3, &e3, &[]).unwrap();
        assert_eq!(r3.restored, [".gitignore"], "{kind}");
        assert_eq!(r3.conflicts(), ["out/extra.js"], "{kind}: file edited after un-ignore is kept as conflict");
        assert_eq!(p.read("out/extra.js"), "edited-after-unignore\n", "{kind}");
    }
}

/// A file that is rewritten with as many bytes as it had, in the second its index entry was made, cannot be told from an untouched
/// one by its times, so git reads it again whenever its entry is not older than the index FILE ("racily clean"). The index that a
/// snapshot works on was a copy made a moment ago, a younger file than every entry, and such a rewrite was taken for no change: the
/// turn did not have it and Undo All did not put it back (CI, 2026-10-26, once: `M src/app.js` was missing from a shadow turn, the
/// test above). The times are set by hand (the index's and the entry's a while back, the rewrite's put back to the entry's), and git is
/// told not to compare the file's change time (`core.trustctime`), which the kernel sets to the clock and no test can set: with it the
/// rewrite had to fall in the very second of the entry's change time, a try in which it did not was made again up to twenty times, and
/// a loaded machine takes more than a second for a try and failed all of them (8 runs of 493 beside eight jobs). No second has to roll
/// over at the right moment now, and the scenario is the same one: the size, the modification time, the inode and the owner are those
/// of the entry, the entry is not older than the index file, and only the bytes differ.
#[test]
fn a_rewrite_of_the_same_size_in_the_second_of_its_entry_is_in_the_turn_in_git_and_shadow() {
    fn set_time(path: &Path, time: SystemTime) {
        std::fs::File::options().write(true).open(path).unwrap().set_modified(time).unwrap();
    }
    let then = UNIX_EPOCH + Duration::from_secs(now() as u64 - 120);
    for kind in ["shadow", "git"] {
        let Some(p) = (if kind == "shadow" { Project::folder("racy") } else { Project::new("racy") }) else { return };
        let shadow = shadow_git_dir_in(&shadows_dir(), &p.dir);
        let index = if kind == "shadow" { shadow.join("index") } else { p.path(".git/index") };
        p.write("src/app.js", "v0\n");
        set_time(&p.path("src/app.js"), then);
        if kind == "git" {
            // The person's own index: its entry for the file is the file's time, which is not older than the index file.
            p.run(&["config", "core.trustctime", "false"]);
            p.commit_all("base");
            set_time(&index, then);
        }
        let start = on_turn_start("s", &p.dir).unwrap().unwrap();
        if kind == "shadow" {
            // The snapshot made the shadow repository; every git that is started after this reads its config.
            p.git(&["--git-dir", shadow.to_str().unwrap(), "config", "core.trustctime", "false"]);
            set_time(&index, then);
        }
        p.write("src/app.js", "v1\n");
        set_time(&p.path("src/app.js"), then);
        // The time of the file was put back by hand, which no look at the times can tell from a file that was not written (on a Unix the change time can, and on a Windows
        // there is none): what the start kept of the folder is dropped, so that the end is asked of git, whose check of an entry against the time of the index is the one that
        // is tried here. A rewrite in the second of the entry that nobody put back is the other test's (`call_count_tests`, as many bytes written within a tick of the clock). Only this
        // folder's is dropped: what is kept is for the whole process, and the tests that run beside this one have their own.
        forget_tree(&Repo::open_or_shadow(&p.dir, &Limits::default()).unwrap());
        let end = on_turn_end("s", &p.dir).unwrap().unwrap();
        assert_eq!(p.changes(&start, &end), ["M src/app.js"], "{kind}: an edit of the same size in the second of its entry was taken for no edit");
        let undone = undo(&p.dir, &start, &end, &[]).unwrap();
        assert_eq!(undone.restored, ["src/app.js"], "{kind}");
        assert_eq!(p.read("src/app.js"), "v0\n", "{kind}");
    }
}

/// The copy of the index that a snapshot works on is as old as the index (b235). `std::fs::copy` gives the copy the time of the copy on
/// Linux (macOS copies the times with the file, which is why the test above never failed on a Mac), and a copy that is younger than
/// every entry makes git trust the entry's size and times: the test above is the proof of what that cost.
#[test]
fn the_copy_of_the_index_that_a_snapshot_works_on_is_as_old_as_the_index() {
    let dir = std::env::temp_dir().join(format!("cursio-copy-index-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let from = dir.join("index");
    std::fs::write(&from, b"DIRC").unwrap();
    let then = SystemTime::now() - Duration::from_secs(120);
    std::fs::File::options().write(true).open(&from).unwrap().set_modified(then).unwrap();
    copy_index(&from, &dir.join("copy")).unwrap();
    let modified = |name: &str| std::fs::metadata(dir.join(name)).unwrap().modified().unwrap();
    assert_eq!(modified("copy"), modified("index"), "the copy has the time of the index, not the time of the copy");
    assert_eq!(std::fs::read(dir.join("copy")).unwrap(), b"DIRC");
    // No index is an error, as it was: the snapshot then begins from what HEAD has.
    assert!(copy_index(&dir.join("none"), &dir.join("copy2")).is_err());
    assert!(!dir.join("copy2").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn undo_neighbours_hand_edits_mode_changes_directories_and_renames_in_git_and_shadow() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    for kind in ["shadow", "git"] {
        let Some(p) = (if kind == "shadow" { Project::folder("neighbours") } else { Project::new("neighbours") }) else { return };
        p.write("clean.txt", "c0\n");
        p.write("edited.txt", "e0\n");
        p.write("script.sh", "#!/bin/sh\necho 0\n");
        p.write("turn_ into_dir.txt", "d0\n");
        p.write("vanish_into_dir.txt", "v0\n");
        p.write("from.txt", "line1\nline2\nline3\n");
        p.write("from_reborn.txt", "alpha\nbeta\ngamma\n");

        // Turn 1 modifies clean.txt, edited.txt, script.sh, turn_ into_dir.txt,
        // deletes vanish_into_dir.txt, and renames from.txt -> to.txt and from_reborn.txt -> to_reborn.txt.
        let s1 = on_turn_start("s", &p.dir).unwrap().unwrap();
        p.write("clean.txt", "c1\n");
        p.write("edited.txt", "e1\n");
        p.write("script.sh", "#!/bin/sh\necho 1\n");
        p.write("turn_ into_dir.txt", "d1\n");
        p.remove("vanish_into_dir.txt");
        p.remove("from.txt");
        p.write("to.txt", "line1\nline2\nline3\n");
        p.remove("from_reborn.txt");
        p.write("to_reborn.txt", "alpha\nbeta\ngamma\n");
        let e1 = on_turn_end("s", &p.dir).unwrap().unwrap();

        // After Turn 1, the person:
        // (a) edits edited.txt by hand;
        p.write("edited.txt", "e2-by-hand\n");
        // (b) changes the executable mode of script.sh (`chmod +x`) without changing its bytes;
        #[cfg(unix)]
        std::fs::set_permissions(p.dir.join("script.sh"), std::fs::Permissions::from_mode(0o755)).unwrap();
        // (c) replaces turn_ into_dir.txt with a non-empty directory, and vanish_into_dir.txt with an empty directory;
        p.remove("turn_ into_dir.txt");
        p.write("turn_ into_dir.txt/inside.txt", "keep-dir\n");
        std::fs::create_dir_all(p.dir.join("vanish_into_dir.txt")).unwrap();
        // (d) edits the rename destination to.txt, and recreates the rename source from_reborn.txt with new content.
        p.write("to.txt", "line1\nline2\nline3\nhand-edit\n");
        p.write("from_reborn.txt", "recreated-by-hand\n");

        let report = undo(&p.dir, &s1, &e1, &[]).unwrap();

        // Untouched paths are undone: clean.txt and from.txt are restored, to_reborn.txt is removed. Where nobody changed the mode of script.sh (the `chmod +x` above is a Unix's), it is untouched too.
        #[cfg(unix)]
        assert_eq!(report.restored, ["clean.txt", "from.txt"], "{kind}");
        #[cfg(windows)]
        assert_eq!(report.restored, ["clean.txt", "from.txt", "script.sh"], "{kind}");
        assert_eq!(report.deleted, ["to_reborn.txt"], "{kind}");
        assert_eq!(p.read("clean.txt"), "c0\n", "{kind}");
        assert_eq!(p.read("from.txt"), "line1\nline2\nline3\n", "{kind}");
        #[cfg(windows)]
        assert_eq!(p.read("script.sh"), "#!/bin/sh\necho 0\n", "{kind}");
        assert!(!p.exists("to_reborn.txt"), "{kind}");

        // Every post-turn change is reported as a conflict and left intact on disk.
        let mut expected_conflicts = vec![
            "edited.txt",
            "from_reborn.txt",
            #[cfg(unix)]
            "script.sh",
            "to.txt",
            "turn_ into_dir.txt",
            "vanish_into_dir.txt",
        ];
        expected_conflicts.sort();
        let mut got_conflicts = report.conflicts();
        got_conflicts.sort();
        assert_eq!(got_conflicts, expected_conflicts, "{kind}: {:?}", report.skipped);
        assert_eq!(p.read("edited.txt"), "e2-by-hand\n", "{kind}");
        #[cfg(unix)]
        assert!(std::fs::metadata(p.dir.join("script.sh")).unwrap().permissions().mode() & 0o111 != 0, "{kind}: chmod +x preserved");
        assert_eq!(p.read("turn_ into_dir.txt/inside.txt"), "keep-dir\n", "{kind}: non-empty directory preserved");
        assert!(p.dir.join("vanish_into_dir.txt").is_dir(), "{kind}: empty directory preserved");
        assert_eq!(p.read("to.txt"), "line1\nline2\nline3\nhand-edit\n", "{kind}: edited rename destination preserved");
        assert_eq!(p.read("from_reborn.txt"), "recreated-by-hand\n", "{kind}: recreated rename source preserved");
    }
}

#[test]
fn a_note_that_says_a_file_was_not_read_names_the_file_in_either_of_the_words_git_has_for_it() {
    assert_eq!(unread_file("not read: unable to index file 'a b.txt'"), Some("a b.txt"));
    assert_eq!(unread_file("not read: open(\"dir/a.txt\"): Permission denied"), Some("dir/a.txt"));
    assert_eq!(unread_file("not read: open(\"a (1).txt\"): Permission denied"), Some("a (1).txt"));
    assert_eq!(unread_file("not read: something that is no file"), None);
    assert_eq!(unread_file("a note of another kind"), None);
}


