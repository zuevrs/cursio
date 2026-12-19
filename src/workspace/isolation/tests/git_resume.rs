//! A making that git stopped on after it had made the folder whole, because a hook of the project failed (`isolation/halt.rs`, `Stopped`): the Worktree is there and is the one that was being made,
//! so Retry goes on in it, with the same words and the commit that was chosen, and makes no second Worktree on a second branch. Where the Worktree is not as it was left (a person has worked in it, or
//! removed it) or never was the making's, Retry makes the next one as it always did, and nothing that is there is written over or removed. The hook is a few lines of `sh` of the test's own that
//! count their runs; git is the real git, in repositories of the test's own, and nothing else is started.

use super::*;
use crate::chat_ui::IsolationHalt;

/// The branches of the repository at `app`, one name each.
pub(super) fn branches(app: &Path) -> Vec<String> {
    git(app, &["for-each-ref", "--format=%(refname:short)", "refs/heads"]).lines().map(str::to_string).collect()
}

/// How many worktrees git lists for `app`, the project itself among them.
pub(super) fn worktrees(app: &Path) -> usize {
    git(app, &["worktree", "list", "--porcelain"]).lines().filter(|line| line.starts_with("worktree ")).count()
}

/// The folder of the first Worktree that was made for the project at `app`: the second of the worktrees git lists.
#[cfg(unix)]
fn worktree_of(app: &Path) -> PathBuf {
    let listed = git(app, &["worktree", "list", "--porcelain"]);
    PathBuf::from(listed.lines().filter_map(|line| line.strip_prefix("worktree ")).nth(1).expect("a Worktree was made"))
}

/// What the Thread in `pane` is told of its held making, when git stopped it.
pub(super) fn stopped(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Option<IsolationHalt> {
    chip(cx, scene, pane)?.making?.halt.filter(|halt| halt.git)
}

/// The first message of a Thread in `pane` that chose `New worktree`, from the branch at `base` of the list of the chip where one is chosen.
fn make(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, base: Option<usize>) {
    ask(cx, scene, pane, IsolationChoice::Look);
    ask(cx, scene, pane, IsolationChoice::Worktree);
    if let Some(at) = base {
        ask(cx, scene, pane, IsolationChoice::Base(at));
    }
    ask(cx, scene, pane, IsolationChoice::Make { words: "fix the build".into(), files: vec!["notes.md".into()] });
}

/// Two presses of the same choice in one breath, as a double click is.
#[cfg(unix)]
fn press_twice(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, choice: IsolationChoice) {
    let (_, handle, workspace) = scene;
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.isolation_choose(pane, choice.clone(), window, cx);
                ws.isolation_choose(pane, choice, window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// How often the hook ran: a line of `record` for each time.
#[cfg(unix)]
pub(super) fn runs(record: &Path) -> usize {
    std::fs::read_to_string(record).map_or(0, |text| text.lines().count())
}

/// Makes the `post-checkout` hook of the repository at `app` write a line to `record` and fail, as the hook of a tool that is not installed does. The repository's own config names the hooks
/// folder, so that whatever the global config of whoever runs the tests says, this is the one that git runs. False where the hook cannot be written.
#[cfg(unix)]
fn failing_hook(app: &Path, record: &Path) -> bool {
    let hooks = app.join(".git/hooks");
    let hook = hooks.join("post-checkout");
    let written = std::fs::create_dir_all(&hooks).and_then(|()| std::fs::write(&hook, format!("#!/bin/sh\necho ran >> \"{}\"\nexit 1\n", record.display())));
    if written.is_err() || crate::os_fs::set_mode(&hook, 0o755).is_err() {
        return false;
    }
    git(app, &["config", "core.hooksPath", &hooks.to_string_lossy()]);
    true
}

/// The cause is mended: the hook is gone, and the next Worktree is made whole.
#[cfg(unix)]
fn mend_the_hook(app: &Path) {
    std::fs::remove_file(app.join(".git/hooks/post-checkout")).expect("the hook was there");
}

/// A repository whose hook fails, a branch `feature/room` at its first commit and a newer commit on the branch it is on, so that a Worktree made from `feature/room` is not one made from
/// where the project is; the place of the world, the repository, the record of the hook and the folder for the Worktrees. None where the hook cannot be written here, said as SKIPPED.
#[cfg(unix)]
pub(super) fn failing_project(name: &str) -> Option<(PathBuf, PathBuf, PathBuf, PathBuf)> {
    let dir = world(name);
    let app = repo(&dir.join("app"));
    git(&app, &["branch", "feature/room"]);
    git(&app, &["commit", "-q", "--allow-empty", "-m", "later"]);
    let record = dir.join("hook.log");
    if !failing_hook(&app, &record) {
        println!("SKIPPED: {name}: a hook cannot be written here");
        let _ = std::fs::remove_dir_all(&dir);
        return None;
    }
    let tasks = dir.join("tasks");
    Some((dir, app, record, tasks))
}

/// The first press, from `feature/room`, which git stops on with the Worktree made whole: the card that holds the making. None, said as SKIPPED, where this git does not stop on a hook that fails
/// (the Thread then went on in the Worktree, and there is nothing to retry).
#[cfg(unix)]
pub(super) fn first_press(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, name: &str) -> Option<IsolationHalt> {
    make(cx, scene, pane, Some(1));
    let held = stopped(cx, scene, pane);
    if held.is_none() {
        println!("SKIPPED: {name}: this git does not stop on a hook that fails");
    }
    held
}

#[cfg(unix)]
#[gpui_kit::test]
fn retry_goes_on_in_the_worktree_that_git_made_before_its_hook_failed_and_makes_no_second_branch(cx: &mut TestAppContext) {
    let Some((dir, app, record, tasks)) = failing_project("resume-go-on") else { return };
    let before = branches(&app);
    let scene = scene(cx, 101, &app, &tasks);
    let Some(halt) = first_press(cx, &scene, 101, "resume-go-on") else { return };
    assert!(halt.retry && halt.failed && !halt.busy, "Retry is offered and nothing runs: {halt:?}");
    let (left, room) = (worktree_of(&app), git(&app, &["rev-parse", "feature/room"]));
    assert_eq!((worktrees(&app), branches(&app).len(), runs(&record)), (2, before.len() + 1, 1), "git made the Worktree and its branch, and its hook ran once: {:?}", branches(&app));
    assert_eq!(git(&left, &["rev-parse", "HEAD"]), room, "from the commit that was chosen");
    assert_eq!(front(cx, &scene), (101, Some(app.clone())), "the Thread did not move");

    // Two presses in one breath make one making of it.
    press_twice(cx, &scene, 101, IsolationChoice::Retry);
    let (pane, folder) = front(cx, &scene);
    assert_ne!(pane, 101, "the Thread went on in a pane of its own");
    let folder = folder.expect("a folder");
    assert_eq!(folder.file_name(), left.file_name(), "in the Worktree that git made, under the first name and with no number after it: {}", folder.display());
    assert_eq!(folder.file_name().and_then(|name| name.to_str()), Some("fix-the-build"));
    assert_eq!((worktrees(&app), branches(&app).len()), (2, before.len() + 1), "no second Worktree and no second branch: {:?}", branches(&app));
    assert_eq!(runs(&record), 1, "git was asked for nothing again, so the hook did not run a second time");
    assert_eq!(git(&folder, &["rev-parse", "HEAD"]), room, "it is still on the commit that was chosen, and not on where the project is");
    // It is a task of Cursio's now, marked as a Worktree that went well is.
    let entry = crate::worktree::list(&app).expect("the worktrees").into_iter().nth(1).expect("the Worktree");
    assert!(entry.origin.made() && entry.base.is_some(), "{entry:?}");
    cx.update(|cx| {
        let chat = scene.2.read(cx).panes[&pane].chat.clone().expect("a Thread");
        assert_eq!(chat.read(cx).held_words(), ["fix the build"], "the first message is the words that were kept");
        assert_eq!(scene.2.read(cx).isolation_for(pane), None, "the choice is spent: the room is behind the Thread");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[gpui_kit::test]
fn retry_makes_the_next_worktree_when_a_person_worked_in_the_one_that_was_left_and_leaves_that_one_as_it_is(cx: &mut TestAppContext) {
    let Some((dir, app, record, tasks)) = failing_project("resume-moved") else { return };
    let before = branches(&app);
    let scene = scene(cx, 102, &app, &tasks);
    let Some(_) = first_press(cx, &scene, 102, "resume-moved") else { return };
    // The person worked in the Worktree that was left, and mended the hook.
    let (left, room) = (worktree_of(&app), git(&app, &["rev-parse", "feature/room"]));
    std::fs::write(left.join("mine.txt"), "mine\n").expect("a file");
    git(&left, &["add", "."]);
    git(&left, &["commit", "-q", "-m", "mine"]);
    let mine = git(&left, &["rev-parse", "HEAD"]);
    mend_the_hook(&app);

    ask(cx, &scene, 102, IsolationChoice::Retry);
    let (pane, folder) = front(cx, &scene);
    assert_ne!(pane, 102, "the Thread went on in a Worktree");
    let folder = folder.expect("a folder");
    assert_eq!(folder.file_name().and_then(|name| name.to_str()), Some("fix-the-build-2"), "in the next one, not in the one that is theirs now");
    assert_eq!((worktrees(&app), branches(&app).len()), (3, before.len() + 2), "the one that was left stays, and one was made beside it: {:?}", branches(&app));
    assert_eq!(git(&folder, &["rev-parse", "HEAD"]), room, "from the commit that was chosen, as the first try had it");
    assert_eq!(git(&app, &["rev-parse", "cursio/fix-the-build"]), mine, "their commit is where it was");
    assert!(left.join("mine.txt").is_file() && git(&left, &["symbolic-ref", "--short", "HEAD"]) == "cursio/fix-the-build", "and their Worktree is as they left it");
    assert_eq!(runs(&record), 1, "the hook was mended, and was not run in the one that was left");
    cx.update(|cx| {
        let chat = scene.2.read(cx).panes[&pane].chat.clone().expect("a Thread");
        assert_eq!(chat.read(cx).held_words(), ["fix the build"], "the first message is the words that were kept");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[gpui_kit::test]
fn retry_makes_the_next_worktree_when_the_one_that_was_left_is_gone_and_removes_nothing(cx: &mut TestAppContext) {
    let Some((dir, app, _record, tasks)) = failing_project("resume-gone") else { return };
    let scene = scene(cx, 103, &app, &tasks);
    let Some(_) = first_press(cx, &scene, 103, "resume-gone") else { return };
    let (left, room) = (worktree_of(&app), git(&app, &["rev-parse", "feature/room"]));
    // The folder was removed by hand: git still lists it, and its branch is there.
    std::fs::remove_dir_all(&left).expect("the folder goes");
    mend_the_hook(&app);

    ask(cx, &scene, 103, IsolationChoice::Retry);
    let (pane, folder) = front(cx, &scene);
    assert_ne!(pane, 103, "the Thread went on in a Worktree");
    let folder = folder.expect("a folder");
    assert_eq!(folder.file_name().and_then(|name| name.to_str()), Some("fix-the-build-2"), "a Worktree that is not there is not gone on in, and its branch is not taken again");
    assert!(!left.exists(), "the folder that was removed is not made again");
    assert_eq!(git(&app, &["rev-parse", "cursio/fix-the-build"]), room, "its branch is not removed, and is where it was");
    assert_eq!(git(&folder, &["rev-parse", "HEAD"]), room, "the next one is made from the commit that was chosen");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[gpui_kit::test]
fn retry_makes_the_worktree_for_the_commit_that_is_chosen_after_git_stopped_and_leaves_the_one_that_was_left(cx: &mut TestAppContext) {
    let Some((dir, app, record, tasks)) = failing_project("resume-chose") else { return };
    let before = branches(&app);
    let scene = scene(cx, 108, &app, &tasks);
    let Some(_) = first_press(cx, &scene, 108, "resume-chose") else { return };
    let (left, room) = (worktree_of(&app), git(&app, &["rev-parse", "feature/room"]));
    // The person chose the branch that the project is on instead of `feature/room`, and mended the hook.
    ask(cx, &scene, 108, IsolationChoice::Base(0));
    mend_the_hook(&app);

    ask(cx, &scene, 108, IsolationChoice::Retry);
    let (pane, folder) = front(cx, &scene);
    assert_ne!(pane, 108, "the Thread went on in a Worktree");
    let folder = folder.expect("a folder");
    assert_eq!(folder.file_name().and_then(|name| name.to_str()), Some("fix-the-build-2"), "a Worktree for what is chosen now, beside the one that was left");
    let project_at = git(&app, &["rev-parse", "HEAD"]);
    assert_ne!(project_at, room, "the two choices are two commits");
    assert_eq!(git(&folder, &["rev-parse", "HEAD"]), project_at, "from the commit that is chosen now");
    assert_eq!((worktrees(&app), branches(&app).len()), (3, before.len() + 2), "the one that was left stays, and one was made beside it: {:?}", branches(&app));
    assert_eq!(git(&left, &["rev-parse", "HEAD"]), room, "the one that was left is as it was");
    assert_eq!(runs(&record), 1, "the hook was mended, and was not run in the one that was left");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_cancel_on_the_card_that_holds_a_worktree_git_made_keeps_it_as_it_is(cx: &mut TestAppContext) {
    let Some((dir, app, record, tasks)) = failing_project("resume-cancel") else { return };
    let scene = scene(cx, 105, &app, &tasks);
    let Some(_) = first_press(cx, &scene, 105, "resume-cancel") else { return };
    let (left, before) = (worktree_of(&app), branches(&app));
    ask(cx, &scene, 105, IsolationChoice::Cancel);
    let chosen = chip(cx, &scene, 105).expect("the chip is there");
    assert!(chosen.worktree && chosen.making.is_none(), "back in the field with New worktree as it was: {chosen:?}");
    // A press that comes after the let-go finds nothing, and nothing is made or removed.
    for choice in [IsolationChoice::Retry, IsolationChoice::GoOn, IsolationChoice::Cancel] {
        ask(cx, &scene, 105, choice);
    }
    assert_eq!((branches(&app), worktrees(&app), runs(&record), left.is_dir()), (before, 2, 1, true));
    assert_eq!(front(cx, &scene), (105, Some(app.clone())), "the Thread did not move");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_window_that_knows_nothing_of_the_stopped_making_never_removes_or_writes_over_what_was_left(cx: &mut TestAppContext) {
    let Some((dir, app, record, tasks)) = failing_project("resume-restart") else { return };
    let first = scene(cx, 106, &app, &tasks);
    let Some(_) = first_press(cx, &first, 106, "resume-restart") else { return };
    let (left, head) = (worktree_of(&app), git(&app, &["rev-parse", "cursio/fix-the-build"]));
    // The app is quit and started again and the same words are sent in a window of the same project. The record of the making is kept in git's folder, but it is offered only to a Thread that
    // holds the same words in its field (`recover.rs`); this Thread holds none, so it is a new task and its Worktree is the next one, as it was when nothing was kept.
    drop(first);
    mend_the_hook(&app);
    let second = scene(cx, 107, &app, &tasks);
    make(cx, &second, 107, None);
    let (pane, folder) = front(cx, &second);
    assert_ne!(pane, 107, "the Thread went on in a Worktree");
    assert_ne!(folder.expect("a folder"), left, "and not in the one that was left, which no Thread of this window asked for");
    assert!(left.is_dir(), "the Worktree that was left is where it was");
    assert_eq!(git(&left, &["symbolic-ref", "--short", "HEAD"]), "cursio/fix-the-build");
    assert_eq!((git(&app, &["rev-parse", "cursio/fix-the-build"]), runs(&record)), (head, 1), "its branch is where it was, and the hook was not run in it again");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A project whose Worktrees cannot be made yet: a file stands where their folder should be. The place of the file, and of the folder that is made once it is gone.
fn blocked(name: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let dir = world(name);
    let app = repo(&dir.join("app"));
    let obstacle = dir.join("blocked");
    std::fs::write(&obstacle, "a file").expect("a file");
    let tasks = obstacle.join("tasks");
    (dir, app, obstacle, tasks)
}

#[gpui_kit::test]
fn a_branch_of_the_name_that_somebody_made_meanwhile_is_not_taken_and_the_retry_makes_one_branch_under_the_next_number(cx: &mut TestAppContext) {
    let (dir, app, obstacle, tasks) = blocked("resume-theirs");
    git(&app, &["commit", "-q", "--allow-empty", "-m", "later"]);
    let scene = scene(cx, 104, &app, &tasks);
    make(cx, &scene, 104, None);
    assert!(stopped(cx, &scene, 104).is_some(), "held at the refusal");
    // Another window made a branch of the name that the task would take, at an earlier commit, after this one had looked at the project; the person took the obstacle away.
    git(&app, &["branch", "cursio/fix-the-build", "HEAD~1"]);
    let theirs = git(&app, &["rev-parse", "cursio/fix-the-build"]);
    std::fs::remove_file(&obstacle).expect("the obstacle is gone");
    let before = branches(&app);
    ask(cx, &scene, 104, IsolationChoice::Retry);
    let (pane, folder) = front(cx, &scene);
    assert_ne!(pane, 104, "the Thread went on in a Worktree");
    assert_eq!(folder.as_deref().and_then(|folder| folder.file_name()).and_then(|name| name.to_str()), Some("fix-the-build-2"), "under the next number, and not on a branch that is theirs");
    assert_eq!(git(&app, &["rev-parse", "cursio/fix-the-build"]), theirs, "their branch is where it was");
    assert_eq!((branches(&app).len(), worktrees(&app)), (before.len() + 1, 2), "one branch, for the Worktree, and none left by the refusal: {:?}", branches(&app));
    let _ = std::fs::remove_dir_all(&dir);
}
