//! The caps on the Worktrees of Tasks (b3715): the rule from facts, what it takes and what it leaves alone against real repositories, the history it writes, the words it says, and the
//! keys of the file that set the caps. The look of the window that comes round by itself is pinned in `workspace/auto_cap_tests.rs`.

use super::*;
use crate::config::{Config, MOST_WORKTREE_COUNT, MOST_WORKTREE_GB};
use crate::disk;
use crate::worktree::clean::History;
use std::fs;
use std::process::Command;
use std::time::{Duration, UNIX_EPOCH};

/// The time of the passes: long after everything below was last used.
const NOW: i64 = 5_000_000;

fn ask(count: u32, open: &[&Path]) -> Ask {
    Ask { now: NOW, caps: Caps { count, gb: 0 }, open: open.iter().map(|folder| folder.to_path_buf()).collect(), removed_command: None }
}

// ---- the rule from facts -------------------------------------------------------------------------------------------------

#[test]
fn a_cap_of_none_is_no_cap_and_what_is_over_is_the_rest() {
    assert_eq!(over_count(10, 0), 0, "no cap");
    assert_eq!((over_count(3, 3), over_count(4, 3), over_count(30, 25), over_count(2, 25)), (0, 1, 5, 0));
    assert_eq!((over_bytes(10, None), over_bytes(10, Some(10)), over_bytes(15, Some(10)), over_bytes(5, Some(10))), (0, 0, 5, 0));
    assert!(!Caps::default().any() && Caps { count: 1, gb: 0 }.any() && Caps { count: 0, gb: 1 }.any());
    assert_eq!(Caps::default().room(), None);
    assert_eq!(Caps { count: 0, gb: 2 }.room(), Some(2 << 30), "a gigabyte is 1,024 megabytes, as the rest of the window counts");
}

#[test]
fn a_worktree_used_within_the_day_or_at_a_time_that_is_not_known_is_spared_and_the_rest_go_oldest_first() {
    assert!(spared(None, NOW), "what cannot be placed in time is not the first to go");
    assert!(spared(Some(NOW - GRACE + 1), NOW));
    assert!(!spared(Some(NOW - GRACE), NOW), "a day to the second is no longer within it");
    let items = [(Some(300), "c"), (Some(100), "a"), (None, "unknown"), (Some(NOW - 10), "new"), (Some(100), "a2"), (Some(200), "b")];
    assert_eq!(order_of(&items, NOW), [1, 4, 5, 0], "a, a2 (the same time: by name), b, c; the unknown and the new are not in it");
    assert!(order_of::<&str>(&[], NOW).is_empty());
}

// ---- the keys ----------------------------------------------------------------------------------------------------------

#[test]
fn the_caps_are_off_unless_the_file_says_a_number_and_a_typing_mistake_is_held_to_what_a_disk_can_hold() {
    assert_eq!((Config::default().worktree_max_count, Config::default().worktree_max_gb), (0, 0), "off");
    let left_out = Config::parse("").unwrap();
    assert_eq!((left_out.worktree_max_count, left_out.worktree_max_gb), (0, 0));
    let set = Config::parse("worktree_max_count = 25\nworktree_max_gb = 50").unwrap();
    assert_eq!((set.worktree_max_count, set.worktree_max_gb), (25, 50));
    let typed = Config::parse("worktree_max_count = 4000000\nworktree_max_gb = 4000000").unwrap();
    assert_eq!((typed.worktree_max_count, typed.worktree_max_gb), (MOST_WORKTREE_COUNT, MOST_WORKTREE_GB));
    assert!(Config::parse("worktree_max_count = -1").is_err(), "a negative number is a fault of the file that is told, never a cap");
    assert!(Config::parse("worktree_max_gb = \"lots\"").is_err());
    assert!(Config::parse("worktree_max_count = true").is_err());
}

// ---- against real repositories -------------------------------------------------------------------------------------------

/// A git of the test's own: none of the user's settings are read or touched.
fn git_of(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(disk::git().expect("git"))
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "init.defaultBranch=main"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .unwrap()
}

fn git_ok(dir: &Path, args: &[&str]) -> String {
    let said = git_of(dir, args);
    assert!(said.status.success(), "{args:?}: {}", String::from_utf8_lossy(&said.stderr));
    String::from_utf8_lossy(&said.stdout).trim().to_string()
}

/// A project `app` with `main` at one commit, in a folder of its own: the folder of the test and the project's path as the system tells it. Where there is no git, or it is refused its
/// hooks folder (the sandbox of an agent), the test is told so, as `SKIPPED`.
fn project(name: &str) -> Option<(PathBuf, PathBuf)> {
    if disk::git().is_none() {
        println!("SKIPPED: {name}: there is no git here");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("cursio-worktree-cap-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let top = dir.join("app");
    fs::create_dir_all(&top).unwrap();
    fs::write(top.join("file.txt"), "hello\n").unwrap();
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

/// The times that git's folder for a Worktree says it was last used at (`touched`), made `secs` after 1970.
fn used_at(top: &Path, name: &str, secs: u64) {
    let admin = top.join(".git").join("worktrees").join(name);
    let at = UNIX_EPOCH + Duration::from_secs(secs);
    for file in [admin.join("logs").join("HEAD"), admin.join("HEAD")] {
        if let Ok(open) = fs::OpenOptions::new().write(true).open(file) {
            open.set_modified(at).expect("a time is set on a file of git's");
        }
    }
}

/// A Task: a Worktree of `top` on the branch `cursio/NAME`, next to the project, with one commit of its own that holds `bytes` bytes; pushed (what the last fetch left of its branch on
/// the remote) or not, and last used `used` seconds after 1970. Its folder as the system tells it, and the commit its branch is at.
fn made(top: &Path, name: &str, bytes: usize, pushed: bool, used: u64) -> (PathBuf, String) {
    let folder = top.parent().unwrap().join("app-worktrees").join(name);
    fs::create_dir_all(folder.parent().unwrap()).unwrap();
    git_ok(top, &["worktree", "add", "-q", "-b", &format!("cursio/{name}"), &folder.display().to_string()]);
    let folder = crate::os_fs::canonical(&folder).unwrap();
    fs::write(folder.join(format!("{name}.txt")), "x".repeat(bytes)).unwrap();
    git_ok(&folder, &["add", "."]);
    git_ok(&folder, &["commit", "-q", "-m", name]);
    let tip = git_ok(&folder, &["rev-parse", "HEAD"]);
    if pushed {
        git_ok(top, &["update-ref", &format!("refs/remotes/origin/cursio/{name}"), &tip]);
    }
    used_at(top, name, used);
    (folder, tip)
}

fn names(report: &Report) -> Vec<&str> {
    report.taken.iter().map(|one| one.name.as_str()).collect()
}

fn branch_tip(top: &Path, name: &str) -> String {
    git_ok(top, &["rev-parse", &format!("refs/heads/cursio/{name}")])
}

#[test]
fn a_project_over_its_cap_loses_the_worktrees_used_longest_ago_and_keeps_their_branches() {
    let Some((dir, top)) = project("count") else { return };
    let tasks: Vec<(PathBuf, String)> = ["a", "b", "c", "d"].iter().enumerate().map(|(at, name)| made(&top, name, 100, true, 1_000_000 * (at as u64 + 1))).collect();
    let report = pass(std::slice::from_ref(&top), &ask(2, &[]));
    assert!(report.trouble.is_empty(), "{:?}", report.trouble);
    assert_eq!(names(&report), ["a", "b"], "the two that were used longest ago, in that order");
    assert!(report.taken.iter().all(|one| one.cap == Cap::Count && one.branch_kept && one.bytes.is_none() && one.project == top), "{:?}", report.taken);
    assert!(!tasks[0].0.exists() && !tasks[1].0.exists(), "their folders are gone");
    assert!(tasks[2].0.is_dir() && tasks[3].0.is_dir(), "and the two newest stay");
    assert_eq!(branch_tip(&top, "a"), tasks[0].1, "the branch is kept with its commit");
    assert_eq!(branch_tip(&top, "b"), tasks[1].1);
    assert!(top.join("file.txt").is_file(), "the project itself is as it was");
    let listed = git_ok(&top, &["worktree", "list"]);
    assert!(!listed.contains("app-worktrees/a ") && !listed.contains("app-worktrees/b ") && listed.contains("app-worktrees/c "), "git forgot the two and not the others: {listed}");
    assert!(pass(std::slice::from_ref(&top), &ask(2, &[])).taken.is_empty(), "at the cap nothing is over, so nothing is taken");
    assert!(pass(std::slice::from_ref(&top), &ask(0, &[])).taken.is_empty(), "with no cap nothing is taken, however many there are");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn the_command_of_the_person_runs_before_each_worktree_that_a_cap_takes_away() {
    let Some((dir, top)) = project("before") else { return };
    // A shell that reads nothing of whoever runs the tests (a Windows one is the one the computer has).
    #[cfg(unix)]
    crate::worktree::TEST_SHELL.with(|shell| *shell.borrow_mut() = Some(PathBuf::from("/bin/sh")));
    let tasks: Vec<(PathBuf, String)> = ["a", "b", "c"].iter().enumerate().map(|(at, name)| made(&top, name, 100, true, 1_000_000 * (at as u64 + 1))).collect();
    // The command writes a word to a file each time it is run, so that the file says how often it was.
    let marker = dir.join("ran.txt");
    let held = Ask { removed_command: Some(format!("echo ran >> \"{}\"", marker.display())), ..ask(2, &[]) };
    let report = pass(std::slice::from_ref(&top), &held);
    assert_eq!(names(&report), ["a"], "{:?}", report.taken);
    assert!(!tasks[0].0.exists() && tasks[1].0.is_dir() && tasks[2].0.is_dir());
    // A shell may write the file as UTF-16 with a mark in front and the end of line of its system: its letters and digits are what it said.
    let said: String = fs::read(&marker).unwrap_or_default().iter().filter(|byte| byte.is_ascii_alphanumeric()).map(|byte| char::from(*byte)).collect();
    assert_eq!(said, "ran", "the command ran once, as Archive Task runs it, for the Worktree that the cap took");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn what_would_be_lost_or_is_locked_stays_and_the_cap_is_then_not_met_and_nothing_else_is_taken_for_it() {
    let Some((dir, top)) = project("stays") else { return };
    let (dirty, _) = made(&top, "dirty", 100, true, 1_000_000);
    fs::write(dirty.join("notes.txt"), "not saved anywhere else\n").unwrap();
    let (unpushed, unpushed_tip) = made(&top, "unpushed", 100, false, 2_000_000);
    let (locked, _) = made(&top, "locked", 100, true, 3_000_000);
    git_ok(&top, &["worktree", "lock", &locked.display().to_string()]);
    let (idle, _) = made(&top, "idle", 100, true, 4_000_000);
    let (newest, _) = made(&top, "newest", 100, true, 4_500_000);
    let report = pass(std::slice::from_ref(&top), &ask(2, &[]));
    assert_eq!(names(&report), ["idle", "newest"], "only what Archive Task would take: the three that are older stay, and the cap stays unmet");
    assert_eq!(fs::read_to_string(dirty.join("notes.txt")).unwrap(), "not saved anywhere else\n", "the file that is not committed is there, as it was");
    assert!(unpushed.is_dir() && locked.is_dir() && dirty.is_dir());
    assert_eq!(branch_tip(&top, "unpushed"), unpushed_tip, "and so is the commit that no remote has");
    assert!(!idle.exists() && !newest.exists());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_worktree_used_in_the_last_day_a_tab_open_in_it_and_one_that_is_not_cursios_are_left_alone() {
    let Some((dir, top)) = project("alone") else { return };
    let (old, _) = made(&top, "old", 100, true, 1_000_000);
    let (open, _) = made(&top, "open", 100, true, 2_000_000);
    let (lately, _) = made(&top, "lately", 100, true, NOW as u64 - 100);
    let (gone, _) = made(&top, "gone", 100, true, 3_000_000);
    // Somebody's own: a Worktree on a branch that is not Cursio's, which is not counted and not taken.
    let own = top.parent().unwrap().join("app-worktrees").join("own");
    git_ok(&top, &["worktree", "add", "-q", "-b", "feature-own", &own.display().to_string()]);
    used_at(&top, "own", 500_000);
    // Four Tasks and a cap of one: three are over; `open` has a tab in it and `lately` was used an instant ago, so `old` and `gone` go and the cap is unmet.
    let report = pass(std::slice::from_ref(&top), &ask(1, &[&open]));
    assert_eq!(names(&report), ["old", "gone"], "{:?}", report.taken);
    assert!(open.is_dir(), "a tab is open in it");
    assert!(lately.is_dir(), "it was used within the day");
    assert!(own.is_dir(), "somebody's own is not Cursio's to take away");
    assert!(!old.exists() && !gone.exists());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn the_cap_on_the_room_takes_the_oldest_until_all_the_worktrees_are_under_it() {
    let Some((dir, top)) = project("room") else { return };
    let tasks: Vec<(PathBuf, String)> = ["a", "b", "c", "d"].iter().enumerate().map(|(at, name)| made(&top, name, 200_000, true, 1_000_000 * (at as u64 + 1))).collect();
    let each = size::measure(&tasks[0].0, Limits::default()).worktree.bytes;
    assert!(each >= 200_000, "a Worktree takes what is in it: {each}");
    // Room for two and a half of them: the first that goes leaves three, the second leaves two, which is under it.
    let room = each * 2 + each / 2;
    let report = run(std::slice::from_ref(&top), &ask(0, &[]), Some(room));
    assert!(report.trouble.is_empty(), "{:?}", report.trouble);
    assert_eq!(names(&report), ["a", "b"]);
    assert!(report.taken.iter().all(|one| one.cap == Cap::Size && one.bytes.is_some_and(|bytes| bytes >= 200_000) && one.branch_kept), "{:?}", report.taken);
    assert!(!tasks[0].0.exists() && !tasks[1].0.exists() && tasks[2].0.is_dir() && tasks[3].0.is_dir());
    assert_eq!(branch_tip(&top, "a"), tasks[0].1, "the branch is kept with its commit");
    // Nothing is over now, and with no room set nothing is measured or taken.
    assert!(run(std::slice::from_ref(&top), &ask(0, &[]), Some(room)).taken.is_empty());
    assert!(run(std::slice::from_ref(&top), &ask(0, &[]), None).taken.is_empty());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_project_with_no_linked_worktree_is_not_looked_at_at_all() {
    let Some((dir, top)) = project("none") else { return };
    let report = pass(std::slice::from_ref(&top), &ask(1, &[]));
    assert!(report.taken.is_empty() && report.trouble.is_empty(), "{report:?}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn what_was_taken_is_written_to_the_history_with_the_cap_that_took_it_and_is_never_told_as_a_task_that_stays() {
    let Some((dir, top)) = project("history") else { return };
    made(&top, "a", 100, true, 1_000_000);
    made(&top, "b", 100, true, 2_000_000);
    let caps = Caps { count: 1, gb: 0 };
    let report = pass(std::slice::from_ref(&top), &Ask { now: NOW, caps, open: Vec::new(), removed_command: None });
    assert_eq!(names(&report), ["a"]);
    let file = dir.join("worktree-clean.jsonl");
    let history = History::at(file.clone());
    history.record_capped(NOW, &report.taken, caps).unwrap();
    let lines: Vec<serde_json::Value> = fs::read_to_string(&file).unwrap().lines().map(|line| serde_json::from_str(line).expect("a line that is json")).collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!((lines[0]["event"].as_str(), lines[0]["why"].as_str(), lines[0]["task"].as_str(), lines[0]["branch"].as_str()), (Some("capped"), Some("count"), Some("a"), Some("cursio/a")));
    assert_eq!((lines[0]["pull_request"].as_i64(), lines[0]["merged_days_ago"].as_i64(), lines[0]["at"].as_i64()), (Some(0), Some(0), Some(NOW)));
    let words = lines[0]["words"].as_str().unwrap();
    assert_eq!(words, words_of(&report.taken[0], caps), "the history holds the words of the Worktree that was taken");
    assert!(words.contains("cursio/a"), "and names the branch that was kept: {words}");
    assert!(history.told().is_empty(), "what a cap took is no Worktree that stays");
    history.record_capped(NOW, &[], caps).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap().lines().count(), 1, "nothing taken writes nothing");
    let _ = fs::remove_dir_all(dir);
}

// ---- the words ---------------------------------------------------------------------------------------------------------

fn taken_of(name: &str, cap: Cap, bytes: Option<u64>, branch_kept: bool) -> Taken {
    Taken {
        project: PathBuf::from("/work/app"),
        folder: PathBuf::from(format!("/work/app-worktrees/{name}")),
        name: name.to_string(),
        branch: format!("cursio/{name}"),
        branch_kept,
        cap,
        bytes,
    }
}

#[test]
fn one_line_says_which_worktrees_a_cap_took_and_why_and_what_became_of_their_branches() {
    let caps = Caps { count: 25, gb: 50 };
    // What the words are is the table's; that the line has what a person needs to know (which Worktree, which cap, how much, the fate of the branch) and is ONE line is the logic.
    assert_eq!(line_for(&[], caps), None, "nothing taken, nothing said");
    let line = |taken: &[Taken]| line_for(taken, caps).expect("a line");
    let by_count = line(&[taken_of("fix", Cap::Count, None, true)]);
    assert!(by_count.contains("fix") && by_count.contains("app") && by_count.contains("25") && !by_count.contains("50"), "the Worktree, its project and the number of the cap that took it: {by_count}");
    let by_room = line(&[taken_of("fix", Cap::Size, Some(1_288_490_189), true)]);
    assert!(by_room.contains("fix") && by_room.contains("50") && by_room.contains(&size::bytes_said(1_288_490_189)) && !by_room.contains("25"), "the cap on the room and what the Worktree took: {by_room}");
    // A branch that is kept is not named; one that went with its Worktree, because git found it merged, is.
    let merged = line(&[taken_of("fix", Cap::Count, None, false)]);
    assert!(merged.contains("cursio/fix") && !by_count.contains("cursio/fix"), "{merged}");
    assert_ne!(merged, by_count);
    // Several are one line: how many and which, and what became of the branches.
    let two = line(&[taken_of("a", Cap::Count, None, true), taken_of("b", Cap::Size, None, true)]);
    assert!(two.contains('2') && two.contains("a, b"), "{two}");
    let mixed = line(&[taken_of("a", Cap::Count, None, true), taken_of("b", Cap::Count, None, false)]);
    assert!(mixed.contains("a, b") && mixed != two, "the branches that went are told apart from all that stay: {mixed}");
    assert!([&by_count, &by_room, &merged, &two, &mixed].iter().all(|text| !text.contains('\n')), "ONE line each");
}
