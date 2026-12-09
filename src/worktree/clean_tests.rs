//! The clean-up of a merged Task's Worktree (`clean.rs`, b872): the rule as a table of facts with the time handed in, and the same rule against
//! real repositories (a project, Tasks made with `git worktree add`, a remote that is only a `refs/remotes/origin/...` the test writes) so that what
//! is said to be cleaned is gone from the disk and what is said to stay is as it was. No network: GitHub is a stand-in `gh` that prints a list.

use super::*;
use crate::disk;
use crate::gitops::Merged;
use std::fs;
use crate::testkit::small::{git_of, git_ok};

/// The moment the tests are at, and the day count they use.
const NOW: i64 = 1_800_000_000;
const DAYS: u32 = 7;

fn ask_at(now: i64) -> Ask {
    Ask { now, days: DAYS, open: Vec::new(), removed_command: None }
}

/// How a Task stands, for the table: files that are not committed, commits that no remote has, and commits that the base has not.
fn standing(changed: usize, alone: usize, ahead: usize) -> State {
    State { branch: Some("cursio/fix".to_string()), base: "main".to_string(), changed, files: Vec::new(), ahead, alone, merged: false, adopted: false, unread: false }
}

#[test]
fn the_days_are_counted_from_the_merge_and_a_task_is_due_at_the_very_moment_they_are_over() {
    let merged_at = NOW - 7 * DAY;
    assert!(due(NOW, merged_at, 7), "exactly seven days: due");
    assert!(!due(NOW - 1, merged_at, 7), "a second short: not yet");
    assert!(due(NOW + 1, merged_at, 7));
    assert!(!due(NOW, NOW - 3 * DAY, 7) && due(NOW, NOW - 3 * DAY, 3) && due(NOW, NOW - 3 * DAY, 1));
    // A time in the future (a clock that is wrong, or a merge dated ahead) is never due, and a huge number of days does not wrap.
    assert!(!due(NOW, NOW + 5, 1));
    assert!(!due(NOW, NOW, u32::MAX) && !due(i64::MAX - 1, i64::MAX, u32::MAX));
    assert!(!due(0, i64::MAX, 1), "saturating, not wrapping");
}

#[test]
fn a_count_of_days_that_a_person_set_is_said_in_the_singular_for_one_and_never_as_one_days() {
    assert_eq!([days_said(1), days_said(2), days_said(7), days_said(365)], ["1 day", "2 days", "7 days", "365 days"]);
}

#[test]
fn the_rule_as_a_table_with_the_time_handed_in() {
    let merged_at = NOW - 8 * DAY;
    let rule = |state: &State, locked: bool, after: Option<usize>, open: bool| verdict(NOW, DAYS, merged_at, state, locked, after, open);
    // Not due: nothing is looked at, whatever else is true, and it says how long is left.
    assert_eq!(verdict(NOW, DAYS, NOW - 3 * DAY, &standing(5, 5, 5), true, Some(9), true), Verdict::Waiting { left: 4 * DAY });
    assert_eq!(verdict(NOW, DAYS, NOW - 7 * DAY + 1, &standing(0, 0, 0), false, Some(0), false), Verdict::Waiting { left: 1 });
    // Nothing to lose: cleaned, and the plain removal is what is asked for.
    assert_eq!(rule(&standing(0, 0, 0), false, Some(0), false), Verdict::Clean(Mode::Remove));
    // Ahead of its base but pushed (a squash merge always leaves the branch ahead): no loss, the same removal.
    assert_eq!(rule(&standing(0, 0, 3), false, Some(0), false), Verdict::Clean(Mode::Remove));
    // Commits that no remote has, which are all the merged pull request's (GitHub deleted the branch and git forgot it): `Merged` (it was `Force`, which takes
    // whatever is in the folder at the moment: b4546), which Archive Task gives for a merged pull request, and the files are looked at again at the removal.
    assert_eq!(rule(&standing(0, 3, 3), false, Some(0), false), Verdict::Clean(Mode::Merged));
    // What stays, and the first reason that is true is the one that is said.
    assert_eq!(rule(&standing(2, 0, 0), false, Some(0), false), Verdict::Stays(Why::Changed(2)), "dirty");
    assert_eq!(rule(&standing(2, 3, 3), false, Some(0), false), Verdict::Stays(Why::Changed(2)), "dirty, and never forced over");
    assert_eq!(rule(&standing(0, 0, 0), true, Some(0), false), Verdict::Stays(Why::Locked), "locked");
    assert_eq!(rule(&standing(2, 0, 0), true, Some(0), true), Verdict::Stays(Why::Locked), "locked comes first");
    assert_eq!(rule(&standing(2, 0, 0), false, Some(0), true), Verdict::Stays(Why::Open), "a tab in it comes before what is in it");
    assert_eq!(rule(&standing(0, 1, 1), false, Some(1), false), Verdict::Stays(Why::AfterTheMerge(Some(1))), "work after the merge");
    assert_eq!(rule(&standing(0, 0, 0), false, Some(4), false), Verdict::Stays(Why::AfterTheMerge(Some(4))), "pushed or not, it is not what was merged");
    assert_eq!(rule(&standing(0, 0, 0), false, None, false), Verdict::Stays(Why::AfterTheMerge(None)), "nothing to compare with is not a yes");
    // Only the days decide the wait, not the number of commits or files.
    assert_eq!(verdict(NOW, 1, NOW - DAY, &standing(0, 0, 0), false, Some(0), false), Verdict::Clean(Mode::Remove), "one day, a day after");
}

#[test]
fn what_a_worktree_that_stays_says_is_one_plain_clause_and_has_a_word_for_the_file() {
    for (why, key, says) in [
        (Why::Locked, "locked", "it is locked"),
        (Why::Changed(1), "changed", "1 file in it is not committed"),
        (Why::Changed(3), "changed", "3 files in it are not committed"),
        (Why::AfterTheMerge(Some(1)), "after-the-merge", "1 commit of it came after the merge"),
        (Why::AfterTheMerge(Some(2)), "after-the-merge", "2 commits of it came after the merge"),
        (Why::AfterTheMerge(None), "after-the-merge", "its commits could not be compared with the merged pull request"),
        (Why::Open, "open", "a tab is open in it"),
        (Why::Git("it has submodules".to_string()), "git", "git would not take it away: it has submodules"),
    ] {
        assert_eq!((why.key(), why.says().as_str()), (key, says), "{why:?}");
    }
}

// ---- against real repositories -------------------------------------------------------

/// A project `app` with `main` at one commit (and a file `file.txt`), in a folder of its own, with the folder of the test and the project's path as the
/// system tells it. Where there is no git, or it is refused its hooks folder (the sandbox of an agent), the test is told so, as `SKIPPED`.
fn project(name: &str) -> Option<(PathBuf, PathBuf)> {
    if disk::git().is_none() {
        println!("SKIPPED: {name}: there is no git here");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("cursio-worktree-clean-{name}-{}", std::process::id()));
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

/// A Task: a worktree of `top` on the branch `cursio/NAME`, next to the project as `app-worktrees/NAME`, with one commit of its own on it. Its
/// folder as the system tells it, and the commit that its branch is at.
fn task(top: &Path, name: &str) -> (PathBuf, String) {
    let folder = top.parent().unwrap().join("app-worktrees").join(name);
    fs::create_dir_all(folder.parent().unwrap()).unwrap();
    git_ok(top, &["worktree", "add", "-q", "-b", &format!("cursio/{name}"), &folder.display().to_string()]);
    let folder = crate::os_fs::canonical(&folder).unwrap();
    let tip = commit(&folder, &format!("work-{name}"));
    (folder, tip)
}

/// A commit on top of where `HEAD` of `dir` is, with a file named after `word`; its hash.
fn commit(dir: &Path, word: &str) -> String {
    fs::write(dir.join(format!("{word}.txt")), format!("{word}\n")).unwrap();
    git_ok(dir, &["add", "."]);
    git_ok(dir, &["commit", "-q", "-m", word]);
    git_ok(dir, &["rev-parse", "HEAD"])
}

/// What the last fetch left of the Task's branch on the remote: it was pushed.
fn pushed(top: &Path, name: &str, commit: &str) {
    git_ok(top, &["update-ref", &format!("refs/remotes/origin/cursio/{name}"), commit]);
}

/// The pull request of `cursio/NAME` that GitHub merged `days` days before `NOW`, at the commit `sha`.
fn merged_as(name: &str, sha: &str, days: i64) -> Merged {
    Merged { number: 12, head: format!("cursio/{name}"), base: "main".to_string(), head_sha: sha.to_string(), at: NOW - days * DAY }
}

/// The project is on `main` still, which a squash merge moved on by one commit that the branch does not have.
fn squash_on_main(top: &Path) {
    commit(top, "squash");
}

fn outcome_of(found: &[Outcome], name: &str) -> What {
    found.iter().find(|outcome| outcome.name == name).unwrap_or_else(|| panic!("no outcome for {name}: {found:?}")).what.clone()
}

fn branch_is_there(top: &Path, name: &str) -> bool {
    git_of(top, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/cursio/{name}")]).status.success()
}

#[test]
fn a_clean_pushed_task_that_was_merged_long_enough_ago_is_cleaned_and_its_branch_and_the_project_are_not_touched() {
    let Some((dir, top)) = project("cleaned") else { return };
    let (folder, tip) = task(&top, "fix");
    pushed(&top, "fix", &tip);
    squash_on_main(&top);
    let found = clean_project(&top, &[merged_as("fix", &tip, 8)], &ask_at(NOW)).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].what, What::Cleaned { branch_kept: true }, "a squash merge leaves the branch not merged: it is kept with its commits");
    assert_eq!((found[0].name.as_str(), found[0].branch.as_str(), found[0].number, found[0].days_ago), ("fix", "cursio/fix", 12, 8));
    assert!(!folder.exists(), "the folder is gone");
    assert!(branch_is_there(&top, "fix"), "the branch is kept");
    assert_eq!(git_ok(&top, &["rev-parse", "refs/heads/cursio/fix"]), tip, "with its commit");
    assert!(top.join("file.txt").is_file() && top.join("squash.txt").is_file(), "the project itself is as it was");
    assert!(!git_ok(&top, &["worktree", "list"]).contains("app-worktrees"), "git forgot the worktree");
    let _ = fs::remove_dir_all(dir);
}

/// What a file says as its letters and digits alone: a shell may write it as UTF-16 with a mark in front and the end of line of its system.
fn letters(file: &Path) -> String {
    fs::read(file).map(|bytes| bytes.iter().filter(|byte| byte.is_ascii_alphanumeric()).map(|byte| char::from(*byte)).collect()).unwrap_or_default()
}

#[test]
fn the_command_of_the_person_runs_before_each_task_that_is_cleaned_away_and_not_for_one_that_stays() {
    let Some((dir, top)) = project("before") else { return };
    // A shell that reads nothing of whoever runs the tests (a Windows one is the one the computer has).
    #[cfg(unix)]
    crate::worktree::TEST_SHELL.with(|shell| *shell.borrow_mut() = Some(PathBuf::from("/bin/sh")));
    let (folder, tip) = task(&top, "fix");
    pushed(&top, "fix", &tip);
    let (dirty, dirty_tip) = task(&top, "dirty");
    fs::write(dirty.join("file.txt"), "changed\n").unwrap();
    squash_on_main(&top);
    // The command writes a word to a file each time it is run, so that the file says how often it was.
    let marker = dir.join("ran.txt");
    let ask = Ask { removed_command: Some(format!("echo ran >> \"{}\"", marker.display())), ..ask_at(NOW) };
    let found = clean_project(&top, &[merged_as("fix", &tip, 8), merged_as("dirty", &dirty_tip, 8)], &ask).unwrap();
    assert_eq!(outcome_of(&found, "fix"), What::Cleaned { branch_kept: true });
    assert_eq!(outcome_of(&found, "dirty"), What::Stays(Why::Changed(1)));
    assert!(!folder.exists() && dirty.is_dir());
    assert_eq!(letters(&marker), "ran", "the command ran once, as Archive Task runs it: for the task that went, and not for the one that stays");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn commits_that_only_the_folder_had_are_no_loss_when_they_are_all_the_merged_pull_requests_and_the_branch_keeps_them() {
    let Some((dir, top)) = project("alone") else { return };
    // The branch was never pushed as far as this repository knows (GitHub deleted it and `fetch --prune` forgot it): `alone` counts them all.
    let (folder, tip) = task(&top, "fix");
    squash_on_main(&top);
    let found = clean_project(&top, &[merged_as("fix", &tip, 9)], &ask_at(NOW)).unwrap();
    assert_eq!(outcome_of(&found, "fix"), What::Cleaned { branch_kept: true });
    assert!(!folder.exists());
    assert_eq!(git_ok(&top, &["rev-parse", "refs/heads/cursio/fix"]), tip, "the commit that no remote has is on the branch that stays");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_task_that_is_not_due_has_no_pull_request_or_was_not_made_by_cursio_is_left_out_and_untouched() {
    let Some((dir, top)) = project("left_out") else { return };
    let (soon, soon_tip) = task(&top, "soon");
    let (nopr, _) = task(&top, "nopr");
    // A worktree of the person's own, on a branch that is not Cursio's and with no mark: not a Task.
    let own = top.parent().unwrap().join("own-folder");
    git_ok(&top, &["worktree", "add", "-q", "-b", "feature/own", &own.display().to_string()]);
    let own_tip = commit(&crate::os_fs::canonical(&own).unwrap(), "own-work");
    let merged = [merged_as("soon", &soon_tip, 3), Merged { head: "feature/own".to_string(), head_sha: own_tip, ..merged_as("own", "abc1234", 30) }];
    let found = clean_project(&top, &merged, &ask_at(NOW)).unwrap();
    assert!(found.is_empty(), "nothing to say of any of them: {found:?}");
    assert!(soon.is_dir() && nopr.is_dir() && own.is_dir(), "every folder is there");
    // The same Task, two days later, is due.
    let later = clean_project(&top, &merged, &ask_at(NOW + 4 * DAY)).unwrap();
    assert_eq!(later.len(), 1, "{later:?}");
    assert_eq!(later[0].name, "soon");
    assert!(own.is_dir(), "never a worktree that Cursio did not make");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn what_would_be_lost_stays_and_says_why_dirty_untracked_locked_after_the_merge_open_and_unknown() {
    let Some((dir, top)) = project("stays") else { return };
    let (dirty, dirty_tip) = task(&top, "dirty");
    fs::write(dirty.join("file.txt"), "changed\n").unwrap();
    let (loose, loose_tip) = task(&top, "loose");
    fs::write(loose.join("notes.txt"), "mine\n").unwrap();
    let (locked, locked_tip) = task(&top, "locked");
    git_ok(&top, &["worktree", "lock", "--reason", "kept", &locked.display().to_string()]);
    let (after, after_tip) = task(&top, "after");
    commit(&after, "more-work");
    let (open, open_tip) = task(&top, "open");
    let (unknown, _) = task(&top, "unknown");
    let merged = [
        merged_as("dirty", &dirty_tip, 10),
        merged_as("loose", &loose_tip, 10),
        merged_as("locked", &locked_tip, 10),
        merged_as("after", &after_tip, 10),
        merged_as("open", &open_tip, 10),
        // The commit that was merged is not in this repository at all.
        merged_as("unknown", "0123456789abcdef0123456789abcdef01234567", 10),
    ];
    let ask = Ask { open: vec![open.join("src")], ..ask_at(NOW) };
    let found = clean_project(&top, &merged, &ask).unwrap();
    assert_eq!(outcome_of(&found, "dirty"), What::Stays(Why::Changed(1)));
    assert_eq!(outcome_of(&found, "loose"), What::Stays(Why::Changed(1)), "a file that git does not have is not committed either");
    assert_eq!(outcome_of(&found, "locked"), What::Stays(Why::Locked));
    assert_eq!(outcome_of(&found, "after"), What::Stays(Why::AfterTheMerge(Some(1))));
    assert_eq!(outcome_of(&found, "open"), What::Stays(Why::Open), "a pane in a folder of it is a tab in it");
    assert_eq!(outcome_of(&found, "unknown"), What::Stays(Why::AfterTheMerge(None)));
    assert_eq!(found.len(), 6, "{found:?}");
    for folder in [&dirty, &loose, &locked, &after, &open, &unknown] {
        assert!(folder.is_dir(), "{} is as it was", folder.display());
    }
    assert_eq!(fs::read_to_string(dirty.join("file.txt")).unwrap(), "changed\n", "the change that was not committed is still there");
    assert_eq!(fs::read_to_string(loose.join("notes.txt")).unwrap(), "mine\n");
    for name in ["dirty", "loose", "locked", "after", "open", "unknown"] {
        assert!(branch_is_there(&top, name));
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_stash_is_the_projects_and_not_the_worktrees_so_it_is_still_there_after_the_worktree_is_cleaned() {
    let Some((dir, top)) = project("stash") else { return };
    let (folder, tip) = task(&top, "fix");
    pushed(&top, "fix", &tip);
    // A change that is put away leaves the folder as clean as it was committed; the stash lives in the project's own git folder.
    fs::write(folder.join("file.txt"), "half done\n").unwrap();
    git_ok(&folder, &["stash", "push", "-q", "-m", "keep-this"]);
    assert!(git_ok(&top, &["stash", "list"]).contains("keep-this"));
    let found = clean_project(&top, &[merged_as("fix", &tip, 8)], &ask_at(NOW)).unwrap();
    assert_eq!(outcome_of(&found, "fix"), What::Cleaned { branch_kept: true });
    assert!(!folder.exists());
    assert!(git_ok(&top, &["stash", "list"]).contains("keep-this"), "the stash is there for the project, as it was");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_branch_name_that_was_used_again_is_judged_by_its_own_commits_and_not_by_the_old_pull_request() {
    let Some((dir, top)) = project("again") else { return };
    // The first Task of the name: merged and cleaned long ago. Its pull request's last commit stays in the repository (the branch kept it).
    let (old_folder, old_tip) = task(&top, "fix");
    git_ok(&top, &["worktree", "remove", "--force", &old_folder.display().to_string()]);
    git_ok(&top, &["branch", "-q", "-m", "cursio/fix", "cursio/fix-old"]);
    squash_on_main(&top);
    // The name is used again, from `main` as it is now, and the new Task has work of its own.
    let (folder, _) = task(&top, "fix");
    let found = clean_project(&top, &[merged_as("fix", &old_tip, 30)], &ask_at(NOW)).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(matches!(found[0].what, What::Stays(Why::AfterTheMerge(Some(count))) if count > 0), "{:?}", found[0].what);
    assert!(folder.is_dir(), "the new Task is not cleaned for the old one's merge");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_task_whose_commit_was_taken_by_a_merge_that_came_later_than_the_newest_of_its_name_is_judged_by_that_one() {
    let Some((dir, top)) = project("newest") else { return };
    let (folder, tip) = task(&top, "fix");
    pushed(&top, "fix", &tip);
    // Two merged pull requests of the name: an old one of another commit and the newest of this one. The newest says when.
    let list = [merged_as("fix", "0123456789abcdef0123456789abcdef01234567", 40), merged_as("fix", &tip, 2)];
    let found = clean_project(&top, &list, &ask_at(NOW)).unwrap();
    assert!(found.is_empty(), "the newest merge is two days old: not yet");
    assert!(folder.is_dir());
    let found = clean_project(&top, &list, &ask_at(NOW + 6 * DAY)).unwrap();
    assert_eq!(outcome_of(&found, "fix"), What::Cleaned { branch_kept: true });
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_folder_that_is_gone_by_hand_is_left_to_git_and_not_made_into_a_report() {
    let Some((dir, top)) = project("gone") else { return };
    let (folder, tip) = task(&top, "fix");
    fs::remove_dir_all(&folder).unwrap();
    let found = clean_project(&top, &[merged_as("fix", &tip, 20)], &ask_at(NOW)).unwrap();
    assert!(found.is_empty(), "there is no folder to clean: {found:?}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_task_that_another_window_took_away_is_gone_by_what_archive_says_in_any_language() {
    use crate::i18n::{Lang, forced};
    let Some((dir, top)) = project("gone-words") else { return };
    // A folder that git does not list as a worktree of the project: what a look says of a task that another window removed after this one listed it.
    let taken = dir.join("app-worktrees").join("taken");
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = forced::speak(lang);
        let why = archive(&top, &taken, Mode::Check).unwrap_err();
        assert!(gone(&why), "{lang:?}: {why}");
        assert!(!gone("it is locked: unlock it with git first"), "{lang:?}: any other reason is not that the folder is gone");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_project_with_no_linked_worktree_is_not_asked_about_at_all() {
    let Some((dir, top)) = project("none") else { return };
    assert!(!has_worktrees(&top));
    let (_, _) = task(&top, "fix");
    assert!(has_worktrees(&top));
    assert!(!has_worktrees(&dir.join("nowhere")));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_project_that_keeps_its_git_folder_anywhere_but_dot_git_is_asked_about_too() {
    // Git keeps its list of the linked worktrees in `worktrees/` of its git folder, wherever that folder is: the passes of the clean-up, of the cap and of the idle days
    // asked only `.git/worktrees`, so a Task of a project in a bare layout was never cleaned, counted or archived. A look at folders is enough: no program is run.
    let listed = |git: &Path| fs::create_dir_all(git.join("worktrees").join("fix")).unwrap();
    let empty = |git: &Path| fs::create_dir_all(git.join("worktrees")).unwrap();

    // A bare layout: `.git` is a file that names `.bare`, where the list is.
    let layout = crate::testkit::scratch::fresh("has-worktrees-layout");
    empty(&layout.join(".bare"));
    fs::write(layout.join(".git"), "gitdir: ./.bare\n").unwrap();
    assert!(!has_worktrees(&layout), "a list with nothing in it has no Task to clean");
    listed(&layout.join(".bare"));
    assert!(has_worktrees(&layout), "the `.git` file names the folder that has the list");

    // The same layout with no `.git` file: `.bare` beside the Worktrees.
    let loose = crate::testkit::scratch::fresh("has-worktrees-loose");
    listed(&loose.join(".bare"));
    assert!(has_worktrees(&loose), "`.bare` is looked in as well");

    // A checkout whose git folder was put elsewhere (`git init --separate-git-dir`): its `.git` file has the whole way.
    let apart = crate::testkit::scratch::fresh("has-worktrees-apart");
    let git_dir = apart.join("git-dir");
    let checkout = apart.join("checkout");
    fs::create_dir_all(&checkout).unwrap();
    listed(&git_dir);
    fs::write(checkout.join(".git"), format!("gitdir: {}\n", git_dir.display())).unwrap();
    assert!(has_worktrees(&checkout), "the whole way in the `.git` file");

    // A bare repository that is the project itself has the list at its top, beside its `HEAD`; a folder with a `worktrees` folder and no `HEAD` is no repository.
    let bare = crate::testkit::scratch::fresh("has-worktrees-bare");
    listed(&bare);
    assert!(!has_worktrees(&bare), "no `HEAD`, no repository");
    fs::write(bare.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    assert!(has_worktrees(&bare), "the list at the top of a bare repository");

    // A linked Worktree is not a project that has Worktrees: its `.git` file names a folder that has none, and a `.git` that says nothing is no folder to look in.
    let linked = crate::testkit::scratch::fresh("has-worktrees-linked");
    let admin = linked.join("main").join(".git").join("worktrees").join("fix");
    fs::create_dir_all(&admin).unwrap();
    let copy = linked.join("fix");
    fs::create_dir_all(&copy).unwrap();
    fs::write(copy.join(".git"), format!("gitdir: {}\n", admin.display())).unwrap();
    assert!(!has_worktrees(&copy), "the Worktree itself is not asked about");
    fs::write(copy.join(".git"), "not a git file at all\n").unwrap();
    assert!(!has_worktrees(&copy), "a `.git` file with no `gitdir:` names nothing");
    assert!(has_worktrees(&linked.join("main")), "the clone that made it is");
}

/// A stand-in `gh` that prints the pull requests of `merged.json` for `pr list` and keeps its calls.
#[cfg(unix)]
fn stand_in_gh(dir: &Path, merged_json: &str) -> PathBuf {
    let bin = dir.join("gh-bin");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("merged.json"), merged_json).unwrap();
    let script = [
        "#!/bin/sh",
        "D=\"$(dirname \"$0\")\"",
        "echo \"$*\" >> \"$D/calls\"",
        "case \"$1 $2\" in",
        "  \"pr list\") cat \"$D/merged.json\"; exit 0 ;;",
        "esac",
        "echo \"stand-in gh: not supported: $*\" >&2",
        "exit 2",
        "",
    ]
    .join("\n");
    crate::testkit::stage::executable(&bin.join("gh"), script)
}

#[cfg(unix)]
fn calls_of(dir: &Path) -> Vec<String> {
    fs::read_to_string(dir.join("gh-bin/calls")).unwrap_or_default().lines().map(str::to_string).collect()
}

#[cfg(unix)]
#[test]
fn a_pass_asks_github_once_for_each_project_that_has_tasks_and_cleans_what_it_says_is_merged_and_due() {
    let Some((dir, top)) = project("pass") else { return };
    let (folder, tip) = task(&top, "fix");
    pushed(&top, "fix", &tip);
    let (waiting, waiting_tip) = task(&top, "waiting");
    pushed(&top, "waiting", &waiting_tip);
    // A project of the person's with no Task at all: GitHub is not asked about it.
    let plain = dir.join("plain");
    fs::create_dir_all(&plain).unwrap();
    git_ok(&plain, &["init", "-q"]);
    let now = crate::limits::rfc3339("2026-11-12T00:00:00Z").unwrap();
    let json = format!(
        r#"[{{"number":12,"headRefName":"cursio/fix","headRefOid":"{tip}","baseRefName":"main","mergedAt":"2026-11-04T00:00:00Z"}},
            {{"number":13,"headRefName":"cursio/waiting","headRefOid":"{waiting_tip}","baseRefName":"main","mergedAt":"2026-11-10T00:00:00Z"}}]"#
    );
    crate::gitops::use_gh_in_tests(Some(stand_in_gh(&dir, &json)));
    let report = pass(&[top.clone(), crate::os_fs::canonical(&plain).unwrap()], &Ask { now, days: 7, open: Vec::new(), removed_command: None });
    crate::gitops::forget_gh_in_tests();
    assert!(report.trouble.is_empty(), "{:?}", report.trouble);
    assert_eq!(report.outcomes.len(), 1, "{:?}", report.outcomes);
    assert_eq!(outcome_of(&report.outcomes, "fix"), What::Cleaned { branch_kept: true });
    assert_eq!(report.outcomes[0].days_ago, 8);
    assert!(!folder.exists() && waiting.is_dir(), "the one that was merged 8 days ago is gone, and the one merged 2 days ago waits");
    let calls = calls_of(&dir);
    assert_eq!(calls.len(), 1, "one question, for the one project that has Tasks: {calls:?}");
    assert!(calls[0].starts_with("pr list --state merged --limit 200 --json"), "{calls:?}");
    let _ = fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[test]
fn a_project_that_github_cannot_be_asked_about_is_trouble_for_the_pass_and_nothing_is_cleaned() {
    let Some((dir, top)) = project("trouble") else { return };
    let (folder, tip) = task(&top, "fix");
    pushed(&top, "fix", &tip);
    // `gh` that is not signed in.
    let bin = dir.join("gh-bin");
    fs::create_dir_all(&bin).unwrap();
    let signed_out = crate::testkit::stage::executable(
        &bin.join("gh"),
        "#!/bin/sh\necho 'To get started with GitHub CLI, please run:  gh auth login' >&2\nexit 4\n",
    );
    crate::gitops::use_gh_in_tests(Some(signed_out));
    let report = pass(std::slice::from_ref(&top), &ask_at(NOW));
    crate::gitops::forget_gh_in_tests();
    assert!(report.outcomes.is_empty(), "{:?}", report.outcomes);
    assert_eq!(report.trouble.len(), 1);
    assert_eq!(report.trouble[0].0, top);
    assert!(report.trouble[0].1.contains("gh auth login"), "{}", report.trouble[0].1);
    assert!(folder.is_dir(), "nothing was cleaned on a guess");
    let _ = fs::remove_dir_all(dir);
}

// ---- the history, and what is told ---------------------------------------------------

fn cleaned(name: &str, days_ago: i64) -> Outcome {
    Outcome {
        project: PathBuf::from("/p/app"),
        folder: PathBuf::from(format!("/p/app-worktrees/{name}")),
        name: name.to_string(),
        branch: format!("cursio/{name}"),
        number: 12,
        days_ago,
        what: What::Cleaned { branch_kept: true },
    }
}

fn stays(name: &str, why: Why) -> Outcome {
    Outcome { what: What::Stays(why), ..cleaned(name, 9) }
}

#[test]
fn the_words_of_each_outcome_say_what_was_done_to_which_task_and_why() {
    assert_eq!(
        words_of(&cleaned("fix", 8)),
        "The Worktree of fix was cleaned away: its pull request #12 was merged 8 days ago, and nothing in it was lost. The branch cursio/fix is kept with its commits."
    );
    assert!(words_of(&cleaned("fix", 0)).contains("merged today") && words_of(&cleaned("fix", 1)).contains("merged 1 day ago"));
    assert!(words_of(&Outcome { what: What::Cleaned { branch_kept: false }, ..cleaned("fix", 8) }).contains("so was the branch cursio/fix"));
    assert_eq!(
        words_of(&stays("docs", Why::Changed(2))),
        "The Worktree of docs stays: 2 files in it are not committed. Its pull request #12 was merged 9 days ago."
    );
}

#[test]
fn one_line_tells_what_was_cleaned_and_what_stays_and_says_nothing_when_there_is_nothing_new() {
    assert_eq!(line_for(&[]), None);
    assert_eq!(
        line_for(&[cleaned("fix", 8)]).as_deref(),
        Some("Cleaned the Worktree of fix: its pull request #12 was merged 8 days ago. The branch is kept.")
    );
    assert_eq!(
        line_for(&[cleaned("fix", 8), cleaned("docs", 9), cleaned("parser", 10)]).as_deref(),
        Some("Cleaned 3 Worktrees of merged Tasks: fix, docs, parser. The branches are kept.")
    );
    // A branch that git found merged went with the Worktree (Archive Task's own rule), and the line says so instead of "kept".
    let branch_gone = Outcome { what: What::Cleaned { branch_kept: false }, ..cleaned("fix", 1) };
    assert_eq!(
        line_for(std::slice::from_ref(&branch_gone)).as_deref(),
        Some("Cleaned the Worktree of fix: its pull request #12 was merged 1 day ago. The branch cursio/fix went with it, as git found it merged.")
    );
    assert_eq!(
        line_for(&[branch_gone, cleaned("docs", 0)]).as_deref(),
        Some("Cleaned 2 Worktrees of merged Tasks: fix, docs. A branch that git found merged went with its Worktree, and the others are kept.")
    );
    assert_eq!(line_for(&[stays("docs", Why::Locked)]).as_deref(), Some("The Worktree of docs stays: it is locked."));
    assert_eq!(
        line_for(&[cleaned("fix", 8), stays("docs", Why::Changed(1))]).as_deref(),
        Some("Cleaned the Worktree of fix: its pull request #12 was merged 8 days ago. The branch is kept. The Worktree of docs stays: 1 file in it is not committed.")
    );
    assert_eq!(
        line_for(&[stays("a", Why::Locked), stays("b", Why::Open)]).as_deref(),
        Some("2 merged Worktrees stay, as something in them would be lost: a, b.")
    );
}

#[test]
fn a_worktree_that_stays_is_said_once_and_again_only_when_the_reason_changes_and_a_cleaned_one_is_always_said() {
    let dir = std::env::temp_dir().join(format!("cursio-worktree-clean-history-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let history = History::at(dir.join(FILE));
    assert!(history.told().is_empty(), "no file: nothing was told");
    let first = [stays("docs", Why::Changed(2)), cleaned("fix", 8)];
    assert_eq!(new_to_tell(&first, &history.told()).len(), 2, "all is new the first time");
    history.record(NOW, &first).unwrap();
    // Said already: the same Worktree and the same reason (the number of files may be another) is not said again; a cleaned one never repeats
    // because it is gone.
    let again = [stays("docs", Why::Changed(5)), stays("parser", Why::Locked)];
    let told = new_to_tell(&again, &history.told());
    assert_eq!(told.iter().map(|outcome| outcome.name.as_str()).collect::<Vec<_>>(), ["parser"], "{told:?}");
    // The reason changes: it is said once more.
    let changed = [stays("docs", Why::Locked)];
    assert_eq!(new_to_tell(&changed, &history.told()).len(), 1);
    history.record(NOW + 5, &changed).unwrap();
    assert!(new_to_tell(&changed, &history.told()).is_empty());
    let _ = fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[test]
fn the_history_file_is_the_persons_alone_has_a_line_for_each_with_the_reason_and_is_cut_back_when_it_has_grown() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = std::env::temp_dir().join(format!("cursio-worktree-clean-file-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join(FILE);
    let history = History::at(file.clone());
    history.record(NOW, &[cleaned("fix", 8), stays("docs", Why::Changed(2))]).unwrap();
    assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600, "what was in the person's folders is the person's alone");
    let text = fs::read_to_string(&file).unwrap();
    let lines: Vec<serde_json::Value> = text.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(lines.len(), 2);
    assert_eq!((lines[0]["event"].as_str(), lines[0]["task"].as_str(), lines[0]["pull_request"].as_u64(), lines[0]["at"].as_i64()), (Some("cleaned"), Some("fix"), Some(12), Some(NOW)));
    assert!(lines[0].get("why").is_none(), "a cleaned one has no reason to keep: {}", lines[0]);
    assert_eq!((lines[1]["event"].as_str(), lines[1]["why"].as_str()), (Some("stays"), Some("changed")));
    assert!(lines[1]["words"].as_str().unwrap().contains("2 files in it are not committed"), "{}", lines[1]);
    // Nothing recorded is nothing written, and a line that is no JSON is no line when what was told is read.
    history.record(NOW, &[]).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
    fs::write(&file, format!("not json\n{text}")).unwrap();
    assert_eq!(history.told().len(), 1);
    // Cut back to the last lines when it is twice as long as what is kept.
    let many: Vec<Outcome> = (0..1001).map(|number| cleaned(&format!("t{number}"), 8)).collect();
    history.record(NOW, &many).unwrap();
    let text = fs::read_to_string(&file).unwrap();
    assert_eq!(text.lines().count(), KEEP_LINES, "cut back to what is kept");
    assert!(text.lines().last().unwrap().contains("\"task\":\"t1000\""), "the newest is the last");
    assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600, "and still the person's alone");
    let _ = fs::remove_dir_all(dir);
}

/// b2467: a pane whose folder is gone (a branch was switched under it) is told by its shell as the shell spelled it, and a shell may spell a folder in other letters and with the slash that leans
/// the other way. Windows reads those as nothing, so the task whose folder it is in stays open.
#[cfg(windows)]
#[test]
fn a_pane_in_a_folder_of_the_task_that_is_gone_keeps_the_task_open_however_the_shell_spells_the_folder() {
    let odd = crate::testkit::odd::Odd::new("clean-open-in");
    let base = crate::os_fs::canonical(odd.path()).unwrap();
    let task = base.join("fix");
    fs::create_dir_all(&task).unwrap();
    let said = |folder: PathBuf| PathBuf::from(folder.to_string_lossy().to_uppercase().replace('\\', "/"));
    assert!(open_in(&task, &[said(task.join("src").join("gone"))]), "a folder of the task that is not there any more");
    assert!(open_in(&task, &[said(task.clone())]), "the folder of the task, as a shell spells it");
    assert!(open_in(&task, &[task.join("src")]), "a folder that is gone, as it was made");
    assert!(!open_in(&task, &[said(base.join("fix2").join("src"))]), "a folder whose name begins with the task's is another folder");
    assert!(!open_in(&task, &[said(base.join("src"))]), "the folder above the task is not in it");
}
