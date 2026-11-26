//! The rule for a Task that nobody has used (b1554): when a Worktree is due, what it takes and what it leaves alone against real repositories, each project's own days, the history it
//! writes and the line that says it once. The key of the file is pinned in `config/project_clean_tests.rs`, and the look of the window that comes round by itself in `workspace/auto_idle_tests.rs`.

use super::*;
use crate::disk;
use crate::worktree::clean::History;
use std::fs;
use std::process::Command;
use std::time::{Duration, UNIX_EPOCH};

/// The time of the passes: long after everything below was last used.
const NOW: i64 = 1_800_000_000;

fn ask(open: &[&Path]) -> Ask {
    Ask { now: NOW, open: open.iter().map(|folder| folder.to_path_buf()).collect(), removed_command: None }
}

/// `days` days before `NOW`, in seconds after 1970.
fn ago(days: i64) -> u64 {
    u64::try_from(NOW - days * DAY).expect("a time after 1970")
}

fn stays(why: Why) -> What {
    What::Stays(why)
}

// ---- the rule from facts -------------------------------------------------------------------------------------------------

#[test]
fn a_worktree_is_due_on_the_very_second_its_days_are_over_and_never_without_days_or_a_time() {
    let at = NOW - 30 * DAY;
    assert!(due(NOW, Some(at), 30), "the days are over at the second");
    assert!(!due(NOW, Some(at + 1), 30), "a second short of them is not");
    assert!(due(NOW, Some(at - 1), 30));
    assert!(!due(NOW, Some(at), 0), "no days is no rule, however long it lay");
    assert!(!due(NOW, None, 30), "what cannot be placed in time is not the first to go");
    assert!(!due(NOW, Some(NOW + 100), 1), "a time that is ahead of the clock is no idleness");
    assert!(due(i64::MAX, Some(0), u32::MAX), "the largest numbers do not wrap");
}

#[test]
fn what_is_safe_goes_and_each_thing_that_would_be_lost_keeps_a_worktree_in_the_order_of_the_questions() {
    let clean = State::default();
    assert_eq!(verdict(false, false, &clean), Verdict::Clean);
    assert_eq!(verdict(true, true, &State { unread: true, changed: 3, ..State::default() }), Verdict::Stays(Why::Locked), "locked first");
    assert_eq!(verdict(false, true, &State { unread: true, changed: 3, ..State::default() }), Verdict::Stays(Why::Open), "then a tab");
    assert_eq!(verdict(false, false, &State { unread: true, changed: 3, ..State::default() }), Verdict::Stays(Why::Unread), "a status that was not read says no files, which is not none");
    assert_eq!(verdict(false, false, &State { changed: 3, alone: 2, ..State::default() }), Verdict::Stays(Why::Changed(3)));
    assert_eq!(verdict(false, false, &State { alone: 2, ..State::default() }), Verdict::Stays(Why::OnlyHere(2)));
    assert_eq!(verdict(false, false, &State { alone: 2, adopted: true, ..State::default() }), Verdict::Clean, "commits that only an adopted branch has stay on a branch that its person knows of");
    // The same rule that Archive Task has: what it calls at risk is what stays.
    for state in [State::default(), State { changed: 1, ..State::default() }, State { alone: 1, ..State::default() }, State { alone: 1, adopted: true, ..State::default() }, State { unread: true, ..State::default() }] {
        assert_eq!(verdict(false, false, &state) == Verdict::Clean, !state.at_risk(), "{state:?}");
    }
}

#[test]
fn a_reason_is_told_once_and_told_again_only_when_it_changes_and_what_was_cleaned_is_always_told() {
    let outcome = |name: &str, what: What| Outcome {
        project: PathBuf::from("/p"),
        folder: PathBuf::from(format!("/p-worktrees/{name}")),
        name: name.to_string(),
        branch: format!("cursio/{name}"),
        days_idle: 40,
        what,
    };
    let found = vec![outcome("a", stays(Why::Changed(2))), outcome("b", What::Cleaned { branch_kept: true }), outcome("c", stays(Why::Open))];
    let told: BTreeSet<(PathBuf, String)> = [(PathBuf::from("/p-worktrees/a"), "changed".to_string()), (PathBuf::from("/p-worktrees/c"), "changed".to_string())].into();
    let new = new_to_tell(&found, &told);
    let names: Vec<&str> = new.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["b", "c"], "a was told for the same reason; c was told for another one");
    assert!(new_to_tell(&[], &told).is_empty());
}

#[test]
fn the_line_says_which_worktree_and_how_long_and_what_became_of_the_branch() {
    let outcome = |name: &str, days: i64, what: What| Outcome {
        project: PathBuf::from("/p"),
        folder: PathBuf::from(format!("/p-worktrees/{name}")),
        name: name.to_string(),
        branch: format!("cursio/{name}"),
        days_idle: days,
        what,
    };
    assert_eq!(line_for(&[]), None, "nothing new, nothing said");
    assert_eq!(
        line_for(&[outcome("old", 40, What::Cleaned { branch_kept: true })]).as_deref(),
        Some("Cleaned the Worktree of old: nobody had used it for 40 days. The branch is kept.")
    );
    assert_eq!(
        line_for(&[outcome("old", 1, What::Cleaned { branch_kept: true })]).as_deref(),
        Some("Cleaned the Worktree of old: nobody had used it for 1 day. The branch is kept.")
    );
    assert_eq!(
        line_for(&[outcome("old", 40, What::Cleaned { branch_kept: false })]).as_deref(),
        Some("Cleaned the Worktree of old: nobody had used it for 40 days. The branch cursio/old went with it, as git found it merged.")
    );
    assert_eq!(
        line_for(&[outcome("a", 31, What::Cleaned { branch_kept: true }), outcome("b", 90, What::Cleaned { branch_kept: true })]).as_deref(),
        Some("Cleaned 2 idle Worktrees of Tasks: a, b. The branches are kept.")
    );
    assert_eq!(
        line_for(&[outcome("a", 31, stays(Why::Changed(1)))]).as_deref(),
        Some("The idle Worktree of a stays: 1 file in it is not committed.")
    );
    assert_eq!(
        line_for(&[outcome("a", 31, stays(Why::OnlyHere(3))), outcome("b", 90, stays(Why::Locked))]).as_deref(),
        Some("2 idle Worktrees stay, as something in them would be lost: a, b.")
    );
    let both = line_for(&[outcome("a", 31, What::Cleaned { branch_kept: true }), outcome("b", 90, stays(Why::Open))]).expect("a line");
    assert_eq!(both, "Cleaned the Worktree of a: nobody had used it for 31 days. The branch is kept. The idle Worktree of b stays: a tab is open in it.");
    for (why, said) in [
        (Why::Locked, "it is locked"),
        (Why::Open, "a tab is open in it"),
        (Why::Changed(1), "1 file in it is not committed"),
        (Why::Changed(4), "4 files in it are not committed"),
        (Why::OnlyHere(1), "1 commit of it is on no remote"),
        (Why::OnlyHere(2), "2 commits of it are on no remote"),
        (Why::Unread, "its changes could not be checked"),
        (Why::Git("it has 3 files with changes".to_string()), "it has 3 files with changes"),
    ] {
        assert_eq!(why.says(), said);
    }
    let words = words_of(&outcome("old", 40, What::Cleaned { branch_kept: true }));
    assert_eq!(words, "The Worktree of old was cleaned away: nobody had used it for 40 days. The branch cursio/old is kept with its commits.");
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
    let dir = std::env::temp_dir().join(format!("cursio-worktree-idle-{name}-{}", std::process::id()));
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

/// A Task: a Worktree of `top` on the branch `cursio/NAME`, next to the project, with one commit of its own; pushed (what the last fetch left of its branch on the remote) or not, and
/// last used `used` seconds after 1970. Its folder as the system tells it, and the commit its branch is at.
fn made(top: &Path, name: &str, pushed: bool, used: u64) -> (PathBuf, String) {
    let folder = top.parent().unwrap().join("app-worktrees").join(name);
    fs::create_dir_all(folder.parent().unwrap()).unwrap();
    git_ok(top, &["worktree", "add", "-q", "-b", &format!("cursio/{name}"), &folder.display().to_string()]);
    let folder = crate::os_fs::canonical(&folder).unwrap();
    fs::write(folder.join(format!("{name}.txt")), "work\n").unwrap();
    git_ok(&folder, &["add", "."]);
    git_ok(&folder, &["commit", "-q", "-m", name]);
    let tip = git_ok(&folder, &["rev-parse", "HEAD"]);
    if pushed {
        git_ok(top, &["update-ref", &format!("refs/remotes/origin/cursio/{name}"), &tip]);
    }
    used_at(top, name, used);
    (folder, tip)
}

fn branch_tip(top: &Path, name: &str) -> String {
    git_ok(top, &["rev-parse", &format!("refs/heads/cursio/{name}")])
}

fn names(report: &Report) -> Vec<(&str, bool)> {
    report.outcomes.iter().map(|one| (one.name.as_str(), matches!(one.what, What::Cleaned { .. }))).collect()
}

#[test]
fn an_idle_task_whose_work_is_on_a_remote_is_cleaned_away_and_its_branch_stays_with_its_commits() {
    let Some((dir, top)) = project("cleans") else { return };
    let (old, tip) = made(&top, "old", true, ago(40));
    let (fresh, _) = made(&top, "fresh", true, ago(5));
    let report = pass(&[(top.clone(), 30)], &ask(&[]));
    assert_eq!(names(&report), [("old", true)], "only the one that lay for the days goes: {report:?}");
    assert_eq!(report.outcomes[0].days_idle, 40);
    assert_eq!(report.outcomes[0].what, What::Cleaned { branch_kept: true });
    assert!(!old.exists(), "the folder of the idle Task is gone");
    assert!(fresh.exists(), "the Task that was used lately is where it was");
    assert_eq!(branch_tip(&top, "old"), tip, "the branch is kept, with its commit");
    assert!(top.join(".git").is_dir() && top.join("file.txt").is_file(), "and the project is as it was");
    assert!(report.trouble.is_empty());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_project_with_no_days_is_left_alone_however_long_its_tasks_lay_and_each_project_has_its_own_days() {
    let Some((dir, top)) = project("per-project") else { return };
    let (stale, _) = made(&top, "stale", true, ago(100));
    assert!(pass(&[(top.clone(), 0)], &ask(&[])).outcomes.is_empty(), "no days is no rule");
    assert!(stale.exists());
    // The same Task is not yet due for a project that waits longer, and is for one that waits less: the days are the project's.
    assert!(pass(&[(top.clone(), 365)], &ask(&[])).outcomes.is_empty(), "a year is not over");
    assert!(stale.exists());
    let other = dir.join("other");
    fs::create_dir_all(&other).unwrap();
    let report = pass(&[(other, 7), (top.clone(), 90)], &ask(&[]));
    assert_eq!(names(&report), [("stale", true)], "a folder that is no project is left out, and 100 days are over for 90");
    assert!(!stale.exists());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn an_idle_task_that_would_lose_work_stays_and_says_why() {
    let Some((dir, top)) = project("stays") else { return };
    let (changed, _) = made(&top, "changed", true, ago(40));
    fs::write(changed.join("changed.txt"), "edited since\n").unwrap();
    used_at(&top, "changed", ago(40));
    let (alone, _) = made(&top, "alone", false, ago(40));
    let (opened, _) = made(&top, "opened", true, ago(40));
    let (locked, _) = made(&top, "locked", true, ago(40));
    git_ok(&top, &["worktree", "lock", &locked.display().to_string()]);
    let report = pass(&[(top.clone(), 30)], &ask(&[opened.as_path()]));
    let found = |name: &str| report.outcomes.iter().find(|one| one.name == name).unwrap_or_else(|| panic!("{name} is in the report: {report:?}")).what.clone();
    assert_eq!(found("changed"), stays(Why::Changed(1)), "a file that is not committed");
    assert_eq!(found("alone"), stays(Why::OnlyHere(1)), "a commit that no remote has");
    assert_eq!(found("opened"), stays(Why::Open), "a tab is open in it");
    assert_eq!(found("locked"), stays(Why::Locked), "somebody wanted it kept");
    for folder in [&changed, &alone, &opened, &locked] {
        assert!(folder.exists(), "{} stays", folder.display());
    }
    assert_eq!(report.outcomes.len(), 4);
    // A pass again, with nothing changed, finds the same four, which the history says were told: nothing is new to tell.
    let history = History::at(dir.join("history.jsonl"));
    let new = new_to_tell(&report.outcomes, &history.told_idle());
    assert_eq!(new.len(), 4, "the first time they are all new");
    history.record_idle(NOW, &new).unwrap();
    let again = pass(&[(top.clone(), 30)], &ask(&[opened.as_path()]));
    assert!(new_to_tell(&again.outcomes, &history.told_idle()).is_empty(), "said once for the same reason");
    // The reason changes (the file was committed, the commit is on no remote now), and that is new.
    git_ok(&changed, &["add", "."]);
    git_ok(&changed, &["commit", "-q", "-m", "more"]);
    used_at(&top, "changed", ago(40));
    let later = pass(&[(top.clone(), 30)], &ask(&[opened.as_path()]));
    let news = new_to_tell(&later.outcomes, &history.told_idle());
    assert_eq!(news.iter().map(|one| (one.name.as_str(), one.what.clone())).collect::<Vec<_>>(), [("changed", stays(Why::OnlyHere(1)))]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_task_that_is_not_cursios_and_a_folder_that_git_lists_and_is_gone_are_not_looked_at() {
    let Some((dir, top)) = project("others") else { return };
    // Somebody's own worktree: no branch of Cursio's, no marker.
    let own = top.parent().unwrap().join("somebodys");
    git_ok(&top, &["worktree", "add", "-q", "-b", "mine", &own.display().to_string()]);
    used_at(&top, "somebodys", ago(400));
    let (gone, _) = made(&top, "gone", true, ago(40));
    fs::remove_dir_all(&gone).unwrap();
    let report = pass(&[(top.clone(), 7)], &ask(&[]));
    assert!(report.outcomes.is_empty(), "{report:?}");
    assert!(own.exists());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn what_was_cleaned_and_what_stays_are_written_with_the_reason_and_the_days_and_read_back_as_told() {
    let Some((dir, top)) = project("history") else { return };
    let (_, _) = made(&top, "old", true, ago(45));
    let (changed, _) = made(&top, "kept", true, ago(45));
    fs::write(changed.join("kept.txt"), "edited since\n").unwrap();
    used_at(&top, "kept", ago(45));
    let report = pass(&[(top.clone(), 30)], &ask(&[]));
    let file = dir.join("history.jsonl");
    let history = History::at(file.clone());
    assert!(history.told_idle().is_empty());
    history.record_idle(NOW, &report.outcomes).unwrap();
    let lines: Vec<serde_json::Value> = fs::read_to_string(&file).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    let by = |task: &str| lines.iter().find(|line| line["task"] == task).unwrap_or_else(|| panic!("{task}: {lines:?}"));
    assert_eq!(by("old")["event"], "idle-cleaned");
    assert_eq!(by("old")["idle_days"], 45);
    assert_eq!(by("old")["pull_request"], 0);
    assert!(by("old").get("why").is_none(), "a Worktree that was cleaned has no reason: {}", by("old"));
    assert!(by("old")["words"].as_str().unwrap().starts_with("The Worktree of old was cleaned away: nobody had used it for 45 days."), "{}", by("old"));
    assert_eq!(by("kept")["event"], "idle-stays");
    assert_eq!(by("kept")["why"], "changed");
    assert!(by("kept")["words"].as_str().unwrap().contains("1 file in it is not committed"), "{}", by("kept"));
    // The reason of what stays is told by its folder; the rule for merged Tasks has its own lines and its own list of what was told.
    let told = history.told_idle();
    assert_eq!(told.len(), 1);
    assert!(told.contains(&(changed.clone(), "changed".to_string())), "{told:?}");
    assert!(history.told().is_empty(), "the lines of this rule are not the lines of the merged rule");
    // A file that cannot be read tells nothing, and an empty record writes nothing.
    assert!(History::at(dir.join("none.jsonl")).told_idle().is_empty());
    history.record_idle(NOW, &[]).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap().lines().count(), 2);
    let _ = fs::remove_dir_all(dir);
}
