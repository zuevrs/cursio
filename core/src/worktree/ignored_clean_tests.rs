//! The clean-ups that run by themselves (the merged Tasks', the idle ones and the caps) take a Worktree through `clean::remove`, and nobody is there to be asked: what Archive Task warns
//! of before it takes a folder, a file that git ignores and that a person may miss, stays, and a folder that holds only what a build makes again goes as it did. Real Worktrees of a
//! throwaway repository, and the look at what git ignores that decides it.

use super::clean::{self, What, Why};
use super::ignored;
use super::idle;
use super::size::Limits;
use super::*;
use crate::testkit::small::{git_of, git_ok};
use std::time::{Duration, UNIX_EPOCH};

/// The moment of the passes: long after everything below was last used.
const NOW: i64 = 1_800_000_000;

/// A project `app` whose `.gitignore` says `ignore`, with one commit, in a folder of its own: the folder of the test and the project's path as the system tells it. Where there is
/// no git, or it is refused its hooks folder (the sandbox of an agent), the test is told so, as `SKIPPED`.
fn project(name: &str, ignore: &str) -> Option<(PathBuf, PathBuf)> {
    if disk::git().is_none() {
        println!("SKIPPED: {name}: there is no git here");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("cursio-ignored-clean-{name}-{}", std::process::id()));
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
    Some((crate::os_fs::canonical(&dir).unwrap(), crate::os_fs::canonical(&top).unwrap()))
}

fn put(dir: &Path, name: &str, text: &str) {
    let path = dir.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A Task: a Worktree of `top` on the branch `cursio/NAME`, next to the project, with one commit of its own that a remote has, and last used `days` days before `NOW`: its folder
/// as the system tells it. Archive Task takes such a Task at once, so what keeps it is only what the tests put in it.
fn made(top: &Path, name: &str, days: i64) -> PathBuf {
    let folder = top.parent().unwrap().join("app-worktrees").join(name);
    fs::create_dir_all(folder.parent().unwrap()).unwrap();
    git_ok(top, &["worktree", "add", "-q", "-b", &format!("cursio/{name}"), &folder.display().to_string()]);
    let folder = crate::os_fs::canonical(&folder).unwrap();
    put(&folder, &format!("{name}.txt"), "work\n");
    git_ok(&folder, &["add", "."]);
    git_ok(&folder, &["commit", "-q", "-m", name]);
    let tip = git_ok(&folder, &["rev-parse", "HEAD"]);
    git_ok(top, &["update-ref", &format!("refs/remotes/origin/cursio/{name}"), &tip]);
    let admin = top.join(".git").join("worktrees").join(name);
    let at = UNIX_EPOCH + Duration::from_secs(u64::try_from(NOW - days * clean::DAY).expect("a time after 1970"));
    for file in [admin.join("logs").join("HEAD"), admin.join("HEAD")] {
        if let Ok(open) = fs::OpenOptions::new().write(true).open(file) {
            open.set_modified(at).expect("a time is set on a file of git's");
        }
    }
    folder
}

fn entry_of(top: &Path, name: &str) -> Entry {
    list(top).unwrap().into_iter().find(|entry| entry.name == name).unwrap_or_else(|| panic!("{name} is not listed"))
}

#[test]
fn a_task_that_holds_what_a_person_would_miss_is_not_taken_by_a_clean_up_that_nobody_watches() {
    let Some((dir, top)) = project("door", ".env\n*.sqlite3\nnotes.txt\ntarget/\nnode_modules/\n") else { return };
    // The name of the Task, what it holds that git ignores, and how many of those files a person would miss.
    type Case = (&'static str, &'static [(&'static str, &'static str)], usize);
    let table: [Case; 6] = [
        ("setting", &[(".env", "TOKEN=1\n")], 1),
        ("database", &[("data/dev.sqlite3", "rows")], 1),
        ("note", &[("notes.txt", "mine\n")], 1),
        ("mixed", &[(".env", "TOKEN=1\n"), ("target/debug/app", "bin")], 1),
        ("built", &[("target/debug/app", "bin"), ("node_modules/left-pad/index.js", "js")], 0),
        ("empty", &[], 0),
    ];
    for (name, files, missed) in table {
        let folder = made(&top, name, 40);
        for (path, text) in files {
            put(&folder, path, text);
        }
        let found = clean::remove(&top, &entry_of(&top, name), Mode::Remove, None);
        if missed == 0 {
            assert!(matches!(found, Some(What::Cleaned { .. })) && !folder.exists(), "{name}: what a build makes again is no reason to stay: {found:?}");
            continue;
        }
        assert_eq!(found, Some(What::Stays(Why::Ignored(missed))), "{name}");
        assert!(folder.is_dir(), "{name}: the folder is where it was");
        for (path, text) in files {
            assert_eq!(fs::read_to_string(folder.join(path)).unwrap(), *text, "{name}: {path} is as it was");
        }
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn the_idle_pass_leaves_the_task_with_a_setting_in_it_and_still_cleans_the_one_beside_it() {
    let Some((dir, top)) = project("idle", ".env\n") else { return };
    let kept = made(&top, "kept", 40);
    put(&kept, ".env", "TOKEN=1\n");
    let cleaned = made(&top, "cleaned", 40);
    let report = idle::pass(&[(top.clone(), 30)], &idle::Ask { now: NOW, open: Vec::new(), removed_command: None });
    let said = |name: &str| report.outcomes.iter().find(|one| one.name == name).map(|one| one.what.clone());
    assert_eq!(said("kept"), Some(idle::What::Stays(idle::Why::Ignored(1))), "{report:?}");
    assert!(matches!(said("cleaned"), Some(idle::What::Cleaned { .. })), "{report:?}");
    assert!(kept.join(".env").is_file() && !cleaned.exists(), "the setting is where it was and the Task with nothing to miss is gone");
    assert_eq!(idle::Why::Ignored(1).key(), clean::Why::Ignored(1).key(), "the history file keeps one word for the reason, whichever pass found it");
    let _ = fs::remove_dir_all(dir);
}

/// The words of a command line, as the program gets them.
fn args_of(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn the_command_line_keeps_a_task_with_what_a_person_would_miss_and_only_force_takes_it() {
    let Some((dir, top)) = project("cli", ".env\ntarget/\n") else { return };
    let repo = top.display().to_string();
    let config = Config::default();
    // What a person types and what the tools of an agent run (`--json`, and never `--force`) for a Task that holds a setting: nothing goes, and the answer is that it was kept.
    let mine = made(&top, "mine", 1);
    put(&mine, ".env", "TOKEN=1\n");
    for words in [args_of(&["mine", "--repo", &repo]), args_of(&["mine", "--json", "--repo", &repo])] {
        assert_eq!(archive_task_in(&config, &words), Ok(1), "{words:?}");
        assert_eq!(fs::read_to_string(mine.join(".env")).unwrap(), "TOKEN=1\n", "{words:?}: the setting is as it was");
    }
    // A Task that holds only what a build makes again goes by the same words, as it did.
    let built = made(&top, "built", 1);
    put(&built, "target/debug/app", "bin");
    assert_eq!(archive_task_in(&config, &args_of(&["built", "--json", "--repo", &repo])), Ok(0));
    assert!(!built.exists(), "what a build makes again is no loss");
    // `--force` is the person's own word, and takes the setting with the folder.
    assert_eq!(archive_task_in(&config, &args_of(&["mine", "--force", "--repo", &repo])), Ok(0));
    assert!(!mine.exists());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_big_folder_of_what_a_build_makes_again_does_not_hide_a_setting_that_comes_after_it() {
    let Some((dir, top)) = project("room", ".env\nnode_modules/\n") else { return };
    let folder = made(&top, "wide", 1);
    for ix in 0..12 {
        put(&folder, &format!("node_modules/pkg/{ix}.js"), "js\n");
    }
    put(&folder, "web/.env", "TOKEN=1\n");
    let entry = entry_of(&top, "wide");
    // A look that is shorter than the folder: git names `node_modules/` before `web/`, and the setting is still seen.
    let small = Limits { entries: 6, ..Limits::default() };
    let found = ignored::look(&entry, small).expect("git answered");
    assert!(found.matters() && found.named == ["web/.env"], "{found:?}");
    assert!(found.cut, "and the look says that it did not go through everything: {found:?}");
    // The look of the clean-ups does not walk what a build makes again at all, so the bound does not come into it.
    let quick = ignored::look_for_loss(&entry, small).expect("git answered");
    assert!(quick.matters() && !quick.cut && quick.build == 0, "{quick:?}");
    let _ = fs::remove_dir_all(dir);
}
