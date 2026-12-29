//! The files that git ignores in a Task's Worktree and that go with it (`ignored`): the ones a person would miss are named, the rest is counted by kind, a copy
//! that holds what it was given is no loss, a folder is counted once, and the look is cut at its bound. None of these says what a sentence says.

use super::ignored::{self, Ignored};
use super::size::Limits;
use super::*;
use crate::testkit::small::{git_of, git_ok};

/// A project with one commit (`file.txt`, and a `.gitignore` that says `ignore`) and a Task made from it. `before` is written into the project before the Task is made, so that
/// what a Task is given is there to be copied. Where there is no git, or it is refused its hooks folder (the sandbox of an agent), the test is told so, as `SKIPPED`.
fn task(name: &str, ignore: &str, before: &[(&str, &str)]) -> Option<(PathBuf, PathBuf)> {
    if disk::git().is_none() {
        println!("SKIPPED: {name}: there is no git here");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("cursio-ignored-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let top = dir.join("app");
    fs::create_dir_all(&top).unwrap();
    fs::write(top.join("file.txt"), "hello\n").unwrap();
    fs::write(top.join(".gitignore"), ignore).unwrap();
    let init = git_of(&top, &["init", "-q"]);
    if !init.status.success() {
        let said = String::from_utf8_lossy(&init.stderr);
        if said.contains(".git/hooks") && said.contains("Operation not permitted") {
            println!("SKIPPED: {name}: git is refused its hooks folder here (Operation not permitted)");
            let _ = fs::remove_dir_all(&dir);
            return None;
        }
        panic!("init: {said}");
    }
    git_ok(&top, &["add", "."]);
    git_ok(&top, &["commit", "-q", "-m", "first"]);
    for (path, text) in before {
        put(&top, path, text);
    }
    let top = crate::os_fs::canonical(&top).unwrap();
    let project = look(&top).unwrap();
    let made = make(&plan(&project, "work", None, &Options::default()).unwrap(), false).unwrap();
    Some((crate::os_fs::canonical(&dir).unwrap(), crate::os_fs::canonical(&made.path).unwrap()))
}

fn put(dir: &Path, name: &str, text: &str) {
    let path = dir.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn looked(path: &Path) -> Ignored {
    ignored::look_at(path, Limits::default()).expect("git was asked and answered")
}

#[test]
fn a_file_that_a_person_would_miss_is_told_from_what_a_build_makes_again() {
    // (path, whether it is named, whether it is what a build makes again)
    let table = [
        (".env", true, false),
        (".env.local", true, false),
        ("web/.env.production", true, false),
        (".envrc", true, false),
        ("data/dev.sqlite3", true, false),
        ("app.DB", true, false),
        ("certs/site.pem", true, false),
        ("config.local.json", true, false),
        ("target/debug/app", false, true),
        ("web/node_modules/left-pad/index.js", false, true),
        ("node_modules/.env", false, true),
        (".venv/lib/python3/site.py", false, true),
        ("packages/ui/dist/main.js", false, true),
        ("src/__pycache__/a.pyc", false, true),
        ("notes.txt", false, false),
        ("scratch/out.log", false, false),
        ("Thumbs.db", false, false),
        (".environment", false, false),
    ];
    for (path, named, build) in table {
        let mut found = Ignored::default();
        found.add(path, ignored::kind_of(path));
        assert_eq!(!found.named.is_empty(), named, "{path}: named");
        assert_eq!(found.build == 1, build, "{path}: what a build makes again");
        assert_eq!(found.named.len() + found.build + found.other, 1, "{path}: it is one thing and is counted once");
    }
}

#[test]
fn only_the_first_few_named_files_are_named_and_the_rest_are_counted_never_listed() {
    let mut found = Ignored::default();
    for ix in 0..40 {
        found.add(&format!("keys/{ix}.pem"), ignored::kind_of("keys/1.pem"));
    }
    assert!(found.named.len() <= 3, "a person is never given a list of forty: {found:?}");
    assert_eq!(found.named.len() + found.other, 40, "what is not named is counted: {found:?}");
    let said = found.words().expect("there is something to say");
    assert!(said.matches("pem").count() <= 3, "{said}");
}

#[test]
fn what_goes_is_said_with_the_names_and_the_counts_and_a_worktree_with_nothing_says_nothing() {
    assert_eq!(Ignored::default().words(), None);
    assert!(Ignored::default().is_empty() && !Ignored::default().matters());
    let found = Ignored { named: vec![".env".to_string(), "data/dev.sqlite3".to_string()], build: 4312, other: 0, cut: false };
    let said = found.words().expect("something goes");
    let plain = said.replace([',', '\u{a0}'], "");
    assert!(said.contains(".env") && said.contains("data/dev.sqlite3") && plain.contains("4312"), "{said}");
    assert!(found.matters(), "a file that is named is one a person may miss");
    let only_build = Ignored { build: 9, ..Ignored::default() };
    assert!(only_build.words().is_some() && !only_build.matters(), "files that a build made are said and are no loss");
}

#[test]
fn the_question_says_nothing_before_the_look_and_where_nothing_goes_and_owns_up_when_git_gave_no_answer() {
    assert_eq!(ignored::said(None), None, "the look has not ended");
    assert_eq!(ignored::said(Some(&Some(Ignored::default()))), None, "nothing goes");
    let (_, matters) = ignored::said(Some(&None)).expect("that files go is so whatever git said");
    assert!(matters, "what could not be read may be something a person would miss, so it is told as a warning");
    let (_, matters) = ignored::said(Some(&Some(Ignored { build: 3, ..Ignored::default() }))).expect("a build's files are said");
    assert!(!matters);
    let (words, matters) = ignored::said(Some(&Some(Ignored { named: vec![".env".to_string()], ..Ignored::default() }))).expect("a setting is said");
    assert!(matters && words.contains(".env"), "{words}");
}

#[test]
fn a_worktree_says_which_of_its_ignored_files_are_a_setting_a_database_and_a_build() {
    let patterns = ".env\n*.sqlite3\n*.tmp\ntarget/\nsecrets/\n";
    let Some((dir, path)) = task("kinds", patterns, &[]) else { return };
    put(&path, ".env", "TOKEN=1\n");
    put(&path, "data/dev.sqlite3", "db");
    put(&path, "secrets/prod.pem", "key");
    put(&path, "secrets/notes.txt", "n");
    put(&path, "scratch.tmp", "t");
    for ix in 0..7 {
        put(&path, &format!("target/debug/f{ix}"), "b");
    }
    // A file that git does not ignore is not one that goes unsaid here: it is a change, and `State` says it.
    put(&path, "new.txt", "new");
    let found = looked(&path);
    let mut named = found.named.clone();
    named.sort();
    assert_eq!(named, [".env", "data/dev.sqlite3", "secrets/prod.pem"], "{found:?}");
    assert_eq!(found.build, 7, "{found:?}");
    assert_eq!(found.other, 2, "the file of a folder that is wholly ignored is counted once, and the file that git names by itself too: {found:?}");
    assert!(!found.cut && found.matters(), "{found:?}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_copy_that_holds_what_the_task_was_given_is_no_loss_until_it_is_written_to() {
    let patterns = ".env\n";
    let Some((dir, path)) = task("copy", patterns, &[(".env", "A=1\n")]) else { return };
    assert!(path.join(".env").exists(), "the Task was given the project's .env");
    let found = looked(&path);
    assert!(found.is_empty(), "the project has it as it is: {found:?}");
    put(&path, ".env", "A=2\n");
    let found = looked(&path);
    assert_eq!(found.named, [".env"], "a copy that was written to is the Task's own: {found:?}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_worktree_that_ignores_nothing_is_an_empty_look_and_a_folder_git_cannot_read_is_no_answer() {
    let Some((dir, path)) = task("nothing", "target/\n", &[]) else { return };
    let found = looked(&path);
    assert!(found.is_empty() && !found.cut, "{found:?}");
    assert_eq!(found.words(), None);
    let outside = std::env::temp_dir().join(format!("cursio-ignored-plain-{}", std::process::id()));
    let _ = fs::remove_dir_all(&outside);
    fs::create_dir_all(&outside).unwrap();
    let entry = Entry {
        path: outside.clone(),
        head: String::new(),
        branch: None,
        locked: false,
        prunable: false,
        origin: Origin::Task,
        name: "plain".to_string(),
        base: None,
        adopted: false,
        copied: Vec::new(),
        manifest: BTreeMap::new(),
    };
    assert_eq!(ignored::look(&entry, Limits::default()), None, "a folder that is no repository is not one with nothing ignored");
    let _ = fs::remove_dir_all(outside);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn the_look_stops_at_its_bound_and_a_roomier_one_counts_all() {
    let Some((dir, path)) = task("bound", "target/\n", &[]) else { return };
    for ix in 0..120 {
        put(&path, &format!("target/debug/deps/f{ix}"), "b");
    }
    let cut = ignored::look_at(&path, Limits { entries: 50, ..Limits::default() }).expect("answered");
    assert!(cut.cut, "{cut:?}");
    assert!(cut.build > 0 && cut.build <= 50, "what was seen is counted and no more: {cut:?}");
    let all = ignored::look_at(&path, Limits { entries: 10_000, ..Limits::default() }).expect("answered");
    assert!(!all.cut && all.build == 120, "{all:?}");
    let started = Instant::now();
    let spent = ignored::look_at(&path, Limits { time: Duration::ZERO, ..Limits::default() }).expect("answered");
    assert!(spent.cut, "{spent:?}");
    assert!(started.elapsed() < crate::testkit::slack_for(Duration::from_secs(5)), "a bound that is used up ends the look at once");
    let _ = fs::remove_dir_all(dir);
}
