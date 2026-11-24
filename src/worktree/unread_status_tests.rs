//! A Task whose `git status` fails is not a Task with nothing in it (b2986). Git that times out, refuses the folder or finds its index broken says
//! nothing of what is in the folder, and `state_of` used to read that as no changes: a Task whose pull request had merged was then taken away with
//! `--force`, uncommitted files with it, and the sheet said that nothing was lost. Here the status of a real Task is made to fail (its index is
//! broken: git says `index file smaller than expected` and ends with 128) and each place that decides on what `state_of` says is asked.

use super::*;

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

/// A repository `app` with `main` at one commit, in a folder of its own. Where there is no git, or it is refused its hooks folder (the sandbox of an
/// agent), the test is told so, as `SKIPPED`, and the answer is `None`.
fn repository(name: &str) -> Option<(PathBuf, PathBuf)> {
    if disk::git().is_none() {
        println!("SKIPPED: {name}: there is no git here");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("cursio-worktree-unread-{name}-{}", std::process::id()));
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
    git_ok(&top, &["config", "core.autocrlf", "false"]);
    git_ok(&top, &["add", "."]);
    git_ok(&top, &["commit", "-q", "-m", "first"]);
    Some((crate::os_fs::canonical(&dir).unwrap(), crate::os_fs::canonical(&top).unwrap()))
}

/// A Task of Cursio's called `name`, made from `main`: its folder.
fn made(top: &Path, name: &str) -> PathBuf {
    let project = look(top).unwrap();
    make(&plan(&project, name, None, &Options::default()).unwrap(), false).unwrap().path
}

/// A commit in the folder of a Task, with a file named after `word`: the commit that no remote has; its hash.
fn commit_in(folder: &Path, word: &str) -> String {
    fs::write(folder.join(format!("{word}.txt")), format!("{word}\n")).unwrap();
    git_ok(folder, &["add", "."]);
    git_ok(folder, &["commit", "-q", "-m", word]);
    git_ok(folder, &["rev-parse", "HEAD"])
}

/// What git keeps of what is staged in the folder of the Task, made into something that is no index: from then on `git status` there ends with 128, and
/// what git says of the branches, which it asks in the project, is as it was.
fn break_the_index(folder: &Path) {
    let admin = git_dir_of(folder).expect("git keeps a folder for the task");
    fs::write(admin.join("index"), b"not an index\n").unwrap();
    assert!(!git_of(folder, &["status", "--porcelain"]).status.success(), "the premise: git cannot say what is in the folder");
}

/// How the Task called `name` stands, with its entry and the project's.
fn standing(top: &Path, name: &str) -> (State, Entry, Entry) {
    let mut entries = list(top).unwrap();
    let at = entries.iter().position(|entry| entry.name == name).unwrap_or_else(|| panic!("{name} is not listed"));
    let (task, main) = (entries.remove(at), entries.remove(0));
    (state_of(&task, &main), task, main)
}

#[test]
fn a_status_that_git_could_not_give_is_a_status_that_was_not_read_and_the_task_is_not_taken_away_on_it() {
    let Some((dir, top)) = repository("state") else { return };
    // One Task with a commit of its own that no remote has, and one with nothing of its own.
    let own = made(&top, "own");
    commit_in(&own, "work");
    let bare = made(&top, "bare");

    // The status comes back whole: nothing is uncommitted, and the facts of the folder are read.
    let (read, ..) = standing(&top, "own");
    assert_eq!((read.unread, read.changed, read.alone), (false, 0, 1), "{read:?}");
    let (clean, ..) = standing(&top, "bare");
    assert!(!clean.unread && !clean.at_risk() && clean.words() == "nothing to lose; merged into main", "{clean:?}");

    break_the_index(&own);
    break_the_index(&bare);

    // It did not: that is a status that was not read, a risk, and its words say so where the files with changes would be said.
    let (unread, ..) = standing(&top, "own");
    assert!(unread.unread && unread.at_risk(), "{unread:?}");
    assert_eq!((unread.changed, unread.alone), (0, 1), "what git still says of the branch is said: {unread:?}");
    assert_eq!(unread.words(), "its changes could not be checked; 1 commit that no other branch has; not merged into main");
    let (nothing, ..) = standing(&top, "bare");
    assert!(nothing.unread && nothing.at_risk(), "a Task with no commit of its own is not 'nothing to lose' while its files are not known: {nothing:?}");
    assert_eq!(nothing.words(), "its changes could not be checked; merged into main");

    // Archive asks and does not take either away: the folders are where they were, and the words say why in a sentence.
    for (name, folder) in [("own", &own), ("bare", &bare)] {
        let kept = archive(&top, folder, Mode::Remove).unwrap();
        assert!(!kept.removed && folder.is_dir() && kept.state.unread, "{name}: {kept:?}");
        let why = kept.kept.as_deref().unwrap_or_default();
        assert!(why.starts_with("its changes could not be checked") && !why.contains("it has its"), "{name}: {why}");
        assert!(archive(&top, folder, Mode::Check).unwrap().state.unread, "{name}: a look says the same");
    }

    // The button that says anyway is the person's word, and it still takes away what git cannot read.
    let forced = archive(&top, &bare, Mode::Force).unwrap();
    assert!(forced.removed && !bare.exists(), "{forced:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_that_is_gone_is_not_unread_it_has_nothing_to_lose() {
    let Some((dir, top)) = repository("gone") else { return };
    let folder = made(&top, "own");
    commit_in(&folder, "work");
    fs::remove_dir_all(&folder).unwrap();
    let (state, ..) = standing(&top, "own");
    assert_eq!((state.unread, state.changed, state.alone), (false, 0, 1), "{state:?}");
    let _ = fs::remove_dir_all(&dir);
}

/// The moment the tests of the clean-up are at, and what a Task's pull request was merged ago.
#[cfg(feature = "gui")]
const NOW: i64 = 1_800_000_000;

#[cfg(feature = "gui")]
#[test]
fn the_clean_up_leaves_a_task_whose_status_could_not_be_read_where_a_merged_pull_request_would_have_it_forced() {
    use super::clean::{self, Verdict, Why};
    let Some((dir, top)) = repository("verdict") else { return };
    let folder = made(&top, "own");
    commit_in(&folder, "work");
    let merged_at = NOW - 8 * clean::DAY;

    // What goes on working: nothing is uncommitted, the commit is only here (GitHub deleted the branch, git forgot it) and the pull request is merged.
    let (read, ..) = standing(&top, "own");
    assert_eq!(clean::verdict(NOW, 7, merged_at, &read, false, Some(0), false), Verdict::Clean(Mode::Force), "{read:?}");

    break_the_index(&folder);
    let (unread, ..) = standing(&top, "own");
    assert_eq!(clean::verdict(NOW, 7, merged_at, &unread, false, Some(0), false), Verdict::Stays(Why::Unread), "{unread:?}");
    assert_eq!((Why::Unread.key(), Why::Unread.says().as_str()), ("unread", "its changes could not be checked"));
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(feature = "gui")]
#[test]
fn the_look_again_at_the_removal_does_not_go_on_a_status_that_did_not_come_back_and_the_whole_pass_leaves_the_folder() {
    use super::clean::{self, What, Why};
    let Some((dir, top)) = repository("again") else { return };
    let folder = made(&top, "own");
    let tip = commit_in(&folder, "work");
    break_the_index(&folder);
    let (_, task, _) = standing(&top, "own");

    // `Force` takes what is not committed too, so the removal looks again first: with the status unread it stays, and says so.
    assert_eq!(clean::remove(&top, &task, Mode::Force, None), Some(What::Stays(Why::Unread)));
    assert!(folder.is_dir(), "the folder is where it was");

    // And the pass as a whole, with the pull request that GitHub merged eight days ago.
    let merged = crate::gitops::Merged { number: 12, head: task.branch.clone().unwrap(), base: "main".to_string(), head_sha: tip, at: NOW - 8 * clean::DAY };
    let found = clean::clean_project(&top, &[merged], &clean::Ask { now: NOW, days: 7, open: Vec::new(), removed_command: None }).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].what, What::Stays(Why::Unread));
    assert!(clean::words_of(&found[0]).contains("stays: its changes could not be checked."), "{}", clean::words_of(&found[0]));
    assert!(folder.is_dir(), "nothing was cleaned on a guess");
    let _ = fs::remove_dir_all(&dir);
}
