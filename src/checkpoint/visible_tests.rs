//! What a person's own git shows of Cursio's checkpoints, and what the checkpoints write into the working folder (`fix172` t4). A person looked at
//! an omp agent whose context held a 287-line `AGENTS.md` while the disk had 192, and blamed a checkpoint (`e40065b`) for the older text. These
//! tests make a project with three turns of checkpoints and read it back as a person reads it, with `git log --all`, `git rev-list --all`,
//! `git for-each-ref`, `git branch -a`, `git stash list` and `git status`, and then list what is in the working folder, byte by byte, before and
//! after: the facts that the answer to him stands on. They run real git in a folder of their own and are skipped where there is none.

use super::*;

/// A project in a folder of its own, taken away when the test is done.
struct Visible {
    base: PathBuf,
    dir: PathBuf,
}

impl Drop for Visible {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

fn git_in(dir: &Path, args: &[&str]) -> std::process::Output {
    let mut command = Command::new(crate::disk::git().expect("git"));
    command
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"])
        .args(["-c", "core.hooksPath=/dev/null", "-c", "core.autocrlf=false", "-c", "init.defaultBranch=main"])
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    crate::testkit::git::hermetic(&mut command).output().expect("git ran")
}

/// What git said on its output, without the last line break.
fn said(dir: &Path, args: &[&str]) -> String {
    let output = git_in(dir, args);
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).trim_end().to_string()
}

fn lines_of(count: usize, what: &str) -> String {
    (1..=count).map(|n| format!("{what} {n}\n")).collect()
}

impl Visible {
    fn new(name: &str) -> Option<Visible> {
        static MADE: AtomicU32 = AtomicU32::new(0);
        crate::disk::git()?;
        let base = std::env::temp_dir().join(format!("cursio-visible-{name}-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("work")).unwrap();
        let base = crate::os_fs::canonical(&base).unwrap();
        let project = Visible { dir: base.join("work"), base };
        said(&project.dir, &["init", "-q"]);
        Some(project)
    }

    fn write(&self, rel: &str, text: &str) {
        let path = self.dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.dir.join(rel)).unwrap()
    }

    /// Every file of the working folder with its bytes, and every folder, as a person's `ls -R` would find them: `.git` is the one thing left out.
    fn tree(&self) -> BTreeMap<String, Option<Vec<u8>>> {
        fn walk(dir: &Path, top: &Path, into: &mut BTreeMap<String, Option<Vec<u8>>>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.file_name().is_some_and(|name| name == ".git") {
                    continue;
                }
                let rel = path.strip_prefix(top).unwrap().to_string_lossy().into_owned();
                if path.is_dir() {
                    into.insert(format!("{rel}/"), None);
                    walk(&path, top, into);
                } else {
                    into.insert(rel, Some(std::fs::read(&path).unwrap()));
                }
            }
        }
        let mut found = BTreeMap::new();
        walk(&self.dir, &self.dir, &mut found);
        found
    }

    /// The names at the top of the git folder, sorted: a program that leaves a file of its own there shows as a name that was not there before.
    fn git_names(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.dir.join(".git")).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }
}

/// The six things a person looks at, as the person's git prints them.
struct Views {
    log_all: String,
    rev_list_all: String,
    for_each_ref: String,
    branch_all: String,
    stash: String,
    status: String,
}

fn views(dir: &Path) -> Views {
    Views {
        log_all: said(dir, &["log", "--all", "--format=%h %s"]),
        rev_list_all: said(dir, &["rev-list", "--all"]),
        for_each_ref: said(dir, &["for-each-ref", "--format=%(objectname:short) %(refname)"]),
        branch_all: said(dir, &["branch", "-a"]),
        stash: said(dir, &["stash", "list"]),
        status: said(dir, &["status", "--short"]),
    }
}

fn show(title: &str, views: &Views) {
    println!("--- {title}");
    println!("$ git log --all --format='%h %s'\n{}", views.log_all);
    println!("$ git rev-list --all\n{}", views.rev_list_all);
    println!("$ git for-each-ref\n{}", views.for_each_ref);
    println!("$ git branch -a\n{}", views.branch_all);
    println!("$ git stash list\n{}", views.stash);
    println!("$ git status --short\n{}", views.status);
}

#[test]
fn three_turns_of_checkpoints_are_seen_by_log_all_and_rev_list_all_and_for_each_ref_and_by_nothing_else() {
    let Some(project) = Visible::new("three-turns") else {
        println!("SKIPPED: git is not here");
        return;
    };
    let dir = project.dir.clone();
    // A project as a person has it: a commit, a branch of its own, a stash of its own, and work that is not committed.
    project.write("AGENTS.md", &lines_of(192, "rule"));
    project.write("README.md", "readme\n");
    project.write("src/main.rs", "fn main() {}\n");
    said(&dir, &["add", "-A"]);
    said(&dir, &["commit", "-q", "-m", "first"]);
    said(&dir, &["branch", "feature"]);
    project.write("README.md", "readme, in a stash\n");
    said(&dir, &["stash", "push", "-q", "-m", "mine"]);
    project.write("scratch.txt", "the person's own work, not committed\n");
    let head = said(&dir, &["rev-parse", "HEAD"]);
    let index = said(&dir, &["ls-files", "--stage"]);
    let log_of_head = said(&dir, &["log", "--format=%h %s"]);
    let names = project.git_names();
    let before = views(&dir);
    show("the project before any checkpoint", &before);

    // Three turns: the agent changes a file, adds one, takes one away; the person changes a file between the turns.
    let scope = "pane-3";
    snapshot(&dir, scope, "1-start").unwrap();
    project.write("AGENTS.md", &lines_of(287, "rule"));
    project.write("notes.txt", "what the agent made\n");
    snapshot(&dir, scope, "1-end").unwrap();
    project.write("README.md", "readme, changed by the person between the turns\n");
    snapshot(&dir, scope, "2-start").unwrap();
    project.write("src/main.rs", "fn main() { println!(\"agent\"); }\n");
    std::fs::remove_file(dir.join("notes.txt")).unwrap();
    snapshot(&dir, scope, "2-end").unwrap();
    snapshot(&dir, scope, "3-start").unwrap();
    project.write("AGENTS.md", &lines_of(192, "rule"));
    snapshot(&dir, scope, "3-end").unwrap();
    let after = views(&dir);
    show("the project after three turns of checkpoints", &after);

    // `git log --all`, `git rev-list --all` and `git for-each-ref` are where the six checkpoints are: they are commits that a ref keeps.
    assert_eq!(after.rev_list_all.lines().count(), before.rev_list_all.lines().count() + 6, "six commits more for `rev-list --all`");
    assert_eq!(after.log_all.lines().count(), before.log_all.lines().count() + 6, "and for `log --all`: {}", after.log_all);
    let refs: Vec<&str> = after.for_each_ref.lines().filter(|line| line.contains("refs/cursio/checkpoints/")).collect();
    assert_eq!(refs.len(), 6, "six refs of their own, none under heads or tags: {}", after.for_each_ref);
    assert!(refs.iter().all(|line| line.contains("refs/cursio/checkpoints/pane-3/")), "{refs:?}");
    // Nothing else shows them: not a branch, not a stash, not the status, and not the commit that HEAD is at.
    assert_eq!(after.branch_all, before.branch_all, "no branch");
    assert!(after.branch_all.contains("feature") && !after.branch_all.contains("cursio"), "{}", after.branch_all);
    assert_eq!(after.stash, before.stash, "the person's own stash is as it was, and holds no checkpoint");
    assert_eq!(said(&dir, &["rev-parse", "HEAD"]), head, "HEAD");
    assert_eq!(said(&dir, &["ls-files", "--stage"]), index, "the person's own index");
    assert_eq!(said(&dir, &["log", "--format=%h %s"]), log_of_head, "`git log` of the branch the person is on");
    // The status is the person's own work and the agent's edits, and nothing of the checkpoints: no line names a ref, a commit or a file of ours.
    assert!(after.status.contains("scratch.txt") && after.status.contains("src/main.rs") && after.status.contains("README.md"), "{}", after.status);
    assert!(!after.status.contains("AGENTS.md"), "AGENTS.md was written back to its committed text by the agent: {}", after.status);
    assert!(!after.status.to_lowercase().contains("cursio") && !after.status.contains("checkpoint"), "{}", after.status);
    assert_eq!(project.git_names(), names, "no index file and no other file of ours is left at the top of the git folder");
}

#[test]
fn a_checkpoint_writes_nothing_into_the_working_folder() {
    let Some(project) = Visible::new("writes-nothing") else {
        println!("SKIPPED: git is not here");
        return;
    };
    let dir = project.dir.clone();
    project.write("AGENTS.md", &lines_of(192, "rule"));
    project.write("src/lib.rs", "pub fn f() {}\n");
    said(&dir, &["add", "-A"]);
    said(&dir, &["commit", "-q", "-m", "first"]);
    project.write("AGENTS.md", &lines_of(287, "rule"));
    let on_disk = project.tree();
    let (status, index, names) = (said(&dir, &["status", "--short"]), said(&dir, &["ls-files", "--stage"]), project.git_names());
    for label in ["1-start", "1-end", "2-start", "2-end"] {
        snapshot(&dir, "pane-1", label).unwrap();
        assert_eq!(project.tree(), on_disk, "after {label}: every file and folder of the working folder, byte for byte (`.git` is not looked at)");
        assert_eq!(said(&dir, &["status", "--short"]), status, "after {label}: `git status`");
        assert_eq!(said(&dir, &["ls-files", "--stage"]), index, "after {label}: the person's own index");
        assert_eq!(project.git_names(), names, "after {label}: nothing is left at the top of the git folder");
    }
    assert_eq!(project.read("AGENTS.md").lines().count(), 287, "the file on the disk is the one the person has: a checkpoint does not put an older text back");
}

#[test]
fn undo_is_the_one_call_that_writes_a_path_and_it_writes_only_the_paths_of_the_turn() {
    let Some(project) = Visible::new("undo-writes") else {
        println!("SKIPPED: git is not here");
        return;
    };
    let dir = project.dir.clone();
    project.write("AGENTS.md", &lines_of(192, "rule"));
    project.write("keep.txt", "the person's\n");
    project.write("src/lib.rs", "pub fn f() {}\n");
    said(&dir, &["add", "-A"]);
    said(&dir, &["commit", "-q", "-m", "first"]);
    let start = snapshot(&dir, "pane-2", "1-start").unwrap();
    project.write("AGENTS.md", &lines_of(287, "rule"));
    project.write("made.txt", "the agent's\n");
    let end = snapshot(&dir, "pane-2", "1-end").unwrap();
    // The person changes a file after the turn: the turn's own change does not include it.
    project.write("keep.txt", "the person's, changed after the turn\n");
    let before = project.tree();
    // A plan reads and writes no path.
    let plan = undo_plan(&dir, &start, &end, &[]).unwrap();
    assert_eq!(project.tree(), before, "a plan writes no file of the working folder");
    assert_eq!(plan.restored, ["AGENTS.md"], "{plan:?}");
    assert_eq!(plan.deleted, ["made.txt"], "{plan:?}");
    assert!(plan.before.is_none() && plan.after.is_none(), "a plan makes no checkpoint");
    // The undo writes the two paths of the turn and no other.
    let report = undo(&dir, &start, &end, &[]).unwrap();
    assert_eq!(report.restored, ["AGENTS.md"], "{report:?}");
    assert_eq!(report.deleted, ["made.txt"], "{report:?}");
    let now = project.tree();
    let changed: Vec<&String> = now.keys().chain(before.keys()).filter(|path| now.get(*path) != before.get(*path)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    assert_eq!(changed, ["AGENTS.md", "made.txt"], "the paths that the undo wrote or took away, and no other");
    assert_eq!(project.read("AGENTS.md").lines().count(), 192, "the older text is put back by the undo, and only by it");
    assert_eq!(project.read("keep.txt"), "the person's, changed after the turn\n");
    // The two checkpoints around the undo are there, so that it can be taken back.
    let labels: Vec<String> = list(&dir, "pane-2").unwrap().into_iter().map(|one| one.label).collect();
    assert!(labels.iter().any(|label| label.ends_with("before-undo")) && labels.iter().any(|label| label.ends_with("after-undo")), "{labels:?}");
}

#[test]
fn a_path_that_somebody_changed_after_the_turn_is_a_conflict_and_is_left_alone_unless_it_is_named() {
    let Some(project) = Visible::new("undo-conflict") else {
        println!("SKIPPED: git is not here");
        return;
    };
    let dir = project.dir.clone();
    project.write("AGENTS.md", &lines_of(192, "rule"));
    said(&dir, &["add", "-A"]);
    said(&dir, &["commit", "-q", "-m", "first"]);
    let start = snapshot(&dir, "pane-4", "1-start").unwrap();
    project.write("AGENTS.md", &lines_of(287, "rule"));
    let end = snapshot(&dir, "pane-4", "1-end").unwrap();
    // The person (or another agent) writes the file again after the turn.
    project.write("AGENTS.md", &lines_of(250, "rule"));
    let report = undo(&dir, &start, &end, &[]).unwrap();
    assert_eq!(report.conflicts(), ["AGENTS.md"], "{report:?}");
    assert_eq!(project.read("AGENTS.md").lines().count(), 250, "left alone: it is not what the turn ended with");
    let forced = undo(&dir, &start, &end, &["AGENTS.md".to_string()]).unwrap();
    assert_eq!(forced.restored, ["AGENTS.md"], "{forced:?}");
    assert_eq!(project.read("AGENTS.md").lines().count(), 192, "put back only when it is named");
}
