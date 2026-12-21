//! A making that was held when the window that held it ended, and a window that is opened after it (`isolation/halt.rs`, `isolation_recover`): the record that the held making kept in git's folder
//! for its Worktree is found again for the Thread that holds the same words in its field, the card says what stopped and what has moved since, and nothing runs, is made or is removed until a press
//! says so. Where the folder, the branch, the commit, the line or the Worktree itself is not the one that was held, the press is refused and nothing is made in its place. The program that is begun
//! again is a window of the same project that is opened after the first is dropped, with what the first held in memory gone; the scene and its helpers are those of `tests.rs`, git is the real git in
//! repositories of the test's own, and the step is a shell line of the test's own that counts how often it ran (nothing else is started).

use super::git_resume::{failing_project, first_press, runs as hook_runs, stopped, worktrees};
use super::halt::{config_says, counting, held, make, runs, worktree_of};
use super::*;
use crate::worktree::halt::held::{checked_in, found_in};

/// The first message of the Thread, as its field holds it.
const WORDS: &str = "fix the build";

/// The field of the Thread in `pane` holds `text`, as typing leaves it, and nothing is let run yet. A Thread that asks the window to look at its folder when it is drawn has it looked at as soon as
/// anything runs, and the Threads of a window that is opened again hold their words from the moment that they are made (a Thread restores its draft then): where a test sets the words of several
/// Threads, each is `put` before any is let run, so that the first look finds them all (`write` lets it run).
fn put(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, text: &str) {
    let (_, handle, workspace) = scene;
    handle
        .update(cx, |_, window, cx| {
            let chat = workspace.read(cx).panes[&pane].chat.clone().expect("a Thread");
            chat.update(cx, |chat, cx| chat.composer.update(cx, |input, cx| input.set_value(text, window, cx)));
        })
        .expect("the window is open");
}

/// The field of the Thread in `pane` holds `text`, as typing leaves it, and what the window had in hand runs.
pub(super) fn write(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, text: &str) {
    put(cx, scene, pane, text);
    cx.run_until_parked();
}

/// The program is quit and begun again: the window of before is gone with all that it held in memory, and a window of the same project is opened. Its Thread in `pane` holds `words` in its field
/// (nothing where there are none), the config gives `command` for a new Worktree (none where it is empty), and the Thread has looked at its folder, as a Thread of a window that is opened does.
pub(super) fn begin_again(cx: &mut TestAppContext, before: Scene, app: &Path, tasks: &Path, pane: PaneId, command: &str, words: &str) -> Scene {
    drop(before);
    super::super::halt::begin_again();
    let now = scene(cx, pane, app, tasks);
    if !command.is_empty() {
        config_says(cx, &now, command);
    }
    if !words.is_empty() {
        write(cx, &now, pane, words);
    }
    ask(cx, &now, pane, IsolationChoice::Look);
    now
}

/// How many records of held makings the project at `app` has in git's folders for its Worktrees.
pub(super) fn records(app: &Path) -> usize {
    found_in(app).len()
}

/// A person switches the Worktree that was left to a branch of their own, as they would in a terminal of theirs. The `post-checkout` hook of the project fails on purpose (`git_resume::failing_hook`):
/// git gives the status of a hook as the status of a switch, so the switch would be reported as failed, and the hook would write a second line in the record that the test reads to see that the
/// making ran it only once. The switch is made where git is told of a folder of hooks that holds none.
fn switch_without_hooks(dir: &Path, worktree: &Path, branch: &str) {
    let none = dir.join("no-hooks");
    std::fs::create_dir_all(&none).expect("a folder that holds no hook");
    git(worktree, &["-c", &format!("core.hooksPath={}", none.display()), "switch", "-q", "-c", branch]);
}

/// Whether `done` comes true, within a little while: what a press lets go of is taken away from the disk by a look that is asked within a blink.
pub(super) fn soon(mut done: impl FnMut() -> bool) -> bool {
    let until = std::time::Instant::now() + crate::testkit::slack_for(std::time::Duration::from_secs(5));
    while std::time::Instant::now() < until {
        if done() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    done()
}

/// A line that stops the step where `ready.txt` is not in the folder, and says something while it does.
fn stops_until_ready() -> String {
    counting("echo nope; test -f ready.txt")
}

/// The first window of a project: the first message is in the field of the Thread in `pane`, the config gives `command`, and the first message is pressed with `New worktree`. The step fails, and the
/// making is held. The window, the folder of the Worktree and the project's place of the tasks.
fn held_once(cx: &mut TestAppContext, name: &str, pane: PaneId, command: &str) -> (PathBuf, PathBuf, PathBuf, Scene, PathBuf) {
    let dir = world(name);
    let app = repo(&dir.join("app"));
    let tasks = dir.join("tasks");
    let first = scene(cx, pane, &app, &tasks);
    config_says(cx, &first, command);
    write(cx, &first, pane, WORDS);
    make(cx, &first, pane);
    let folder = worktree_of(&app);
    assert!(held(cx, &first, pane).is_some_and(|halt| halt.failed && halt.retry), "the making is held");
    (dir, app, tasks, first, folder)
}

#[gpui_kit::test]
fn a_making_held_when_the_window_ended_is_held_again_for_the_thread_with_its_words_and_goes_on_only_by_the_presses(cx: &mut TestAppContext) {
    let command = stops_until_ready();
    let (dir, app, tasks, first, folder) = held_once(cx, "recover-cycle", 91, &command);
    assert_eq!((runs(&folder), records(&app)), (Some(1), 1), "the step ran once, and the making is kept in git's folder for the Worktree");

    // The program is begun again, a window of the same project is opened, and its Thread holds the words of the message: the making is held for it, as it was.
    let second = begin_again(cx, first, &app, &tasks, 92, &command, WORDS);
    let halt = held(cx, &second, 92).expect("the making is held again, for the Thread that holds its words");
    assert!(halt.failed && halt.retry && !halt.busy && halt.refused.is_none(), "{halt:?}");
    assert!(halt.words.starts_with("Your command for a new Worktree stopped after ") && halt.words.contains("exited with code 1"), "which step, and how it ended: {}", halt.words);
    assert!(halt.command.contains("test -f ready.txt") && halt.output.iter().any(|line| line == "nope"), "the line that was run and the end of what it said: {halt:?}");
    assert_eq!(front(cx, &second).0, 92, "the Thread does not go on by itself");
    assert_eq!((runs(&folder), worktrees(&app), records(&app)), (Some(1), 2, 1), "finding the making ran nothing, made no second Worktree and removed nothing");

    // Retry is a press, and it is the press that runs the step: once, in the folder of the Worktree that was held.
    std::fs::write(folder.join("ready.txt"), "yes").expect("a file in the Worktree");
    ask(cx, &second, 92, IsolationChoice::Retry);
    assert_eq!(runs(&folder), Some(2), "the step ran once more, because Retry was pressed");
    let halt = held(cx, &second, 92).expect("held until the Thread is told to go on");
    assert!(!halt.failed && halt.refused.is_none() && front(cx, &second).0 == 92, "{halt:?}");
    assert_eq!(found_in(&app).iter().map(|record| record.held.steps.len()).collect::<Vec<_>>(), [0], "the record says that nothing is left that failed");

    // The program is begun again once more: what the Retry mended is what is found.
    let third = begin_again(cx, second, &app, &tasks, 93, &command, WORDS);
    let halt = held(cx, &third, 93).expect("held again, with nothing left that failed");
    assert!(!halt.failed && !halt.retry && halt.refused.is_none(), "nothing is left to run, and Continue is the way on: {halt:?}");
    assert_eq!((runs(&folder), worktrees(&app)), (Some(2), 2), "nothing ran and nothing was made");

    // Continue is the person's word: the Thread goes on in the Worktree that was held, with the first message, and nobody holds the making any more.
    ask(cx, &third, 93, IsolationChoice::GoOn);
    let (pane, there) = front(cx, &third);
    assert!(pane != 93 && there.as_deref() == Some(folder.as_path()), "the Thread went on in the Worktree that was held: {pane} {there:?}");
    assert!(soon(|| records(&app) == 0), "the record of the making is gone");
    assert_eq!((worktrees(&app), runs(&folder)), (2, Some(2)), "no second Worktree, and nothing ran");
    cx.update(|cx| {
        let chat = third.2.read(cx).panes[&pane].chat.clone().expect("a Thread");
        assert_eq!(chat.read(cx).held_words(), [WORDS], "the first message is the words that were kept");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_making_found_again_where_the_branch_the_commit_or_the_line_is_not_what_it_was_is_refused_and_runs_nothing(cx: &mut TestAppContext) {
    let command = stops_until_ready();
    let (dir, app, tasks, first, folder) = held_once(cx, "recover-moved", 91, &command);
    let (branch, head) = (git(&folder, &["symbolic-ref", "--short", "HEAD"]), git(&folder, &["rev-parse", "HEAD"]));

    // Another branch in the folder: the card says so at once, a Retry that is pressed runs nothing, and Continue does not go on in a folder that is not the Worktree of the task.
    git(&folder, &["switch", "-q", "-c", "elsewhere"]);
    let second = begin_again(cx, first, &app, &tasks, 92, &command, WORDS);
    let halt = held(cx, &second, 92).expect("held again, with what has moved told on it");
    assert!(halt.refused.as_deref().is_some_and(|said| said.contains("another branch")), "{halt:?}");
    ask(cx, &second, 92, IsolationChoice::Retry);
    ask(cx, &second, 92, IsolationChoice::GoOn);
    assert_eq!((runs(&folder), front(cx, &second).0, worktrees(&app)), (Some(1), 92, 2), "nothing ran, the Thread did not move and nothing was made");
    assert!(held(cx, &second, 92).is_some_and(|halt| halt.refused.is_some()), "and the making is still held");
    git(&folder, &["switch", "-q", &branch]);

    // Another commit on the branch.
    git(&folder, &["commit", "-q", "--allow-empty", "-m", "worked on"]);
    let third = begin_again(cx, second, &app, &tasks, 93, &command, WORDS);
    let halt = held(cx, &third, 93).expect("held again");
    assert!(halt.refused.as_deref().is_some_and(|said| said.contains("another commit")), "{halt:?}");
    ask(cx, &third, 93, IsolationChoice::Retry);
    assert_eq!((runs(&folder), front(cx, &third).0), (Some(1), 93), "nothing ran, and the Thread did not move");
    git(&folder, &["reset", "-q", "--hard", &head]);

    // The line that the config gives is another one: it is not the line that failed.
    let fourth = begin_again(cx, third, &app, &tasks, 94, &counting("echo other"), WORDS);
    let halt = held(cx, &fourth, 94).expect("held again");
    assert!(halt.refused.as_deref().is_some_and(|said| said.contains("not the one that failed")), "{halt:?}");
    ask(cx, &fourth, 94, IsolationChoice::Retry);
    assert_eq!(runs(&folder), Some(1), "the line that the config gives now was not run in its place");

    // Put back where it was, with the line that failed, nothing is in the way: the same making is found, and a press runs it.
    std::fs::write(folder.join("ready.txt"), "yes").expect("a file in the Worktree");
    let fifth = begin_again(cx, fourth, &app, &tasks, 95, &command, WORDS);
    assert!(held(cx, &fifth, 95).is_some_and(|halt| halt.refused.is_none()), "put back, it stands again");
    ask(cx, &fifth, 95, IsolationChoice::Retry);
    assert_eq!((runs(&folder), worktrees(&app)), (Some(2), 2), "the step ran once, in the one Worktree");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_making_found_again_where_the_folder_is_another_worktree_or_gone_is_refused_and_makes_nothing_in_its_place(cx: &mut TestAppContext) {
    let command = stops_until_ready();
    let (dir, app, tasks, first, folder) = held_once(cx, "recover-folder", 91, &command);
    let before = git(&app, &["for-each-ref", "--format=%(refname:short)", "refs/heads"]);

    // The folder names the project's own folder of git's: it is no longer the Worktree that was made, whatever branch and commit it shows.
    let own = std::fs::read_to_string(folder.join(".git")).expect("the file that names git's folder for the Worktree");
    std::fs::write(folder.join(".git"), format!("gitdir: {}\n", app.join(".git").display())).expect("a file");
    let second = begin_again(cx, first, &app, &tasks, 92, &command, WORDS);
    let halt = held(cx, &second, 92).expect("held again, with what has moved told on it");
    assert!(halt.refused.as_deref().is_some_and(|said| said.contains("not the Worktree that was made")), "{halt:?}");
    ask(cx, &second, 92, IsolationChoice::Retry);
    ask(cx, &second, 92, IsolationChoice::GoOn);
    assert_eq!((runs(&folder), front(cx, &second).0, worktrees(&app)), (Some(1), 92, 2), "nothing ran, the Thread did not move and nothing was made");
    std::fs::write(folder.join(".git"), own).expect("put back");

    // The folder was removed by hand: it is not made again, the project's own folder is not used in its place, and the Worktree that git still lists is not taken away.
    std::fs::remove_dir_all(&folder).expect("the folder goes");
    let third = begin_again(cx, second, &app, &tasks, 93, &command, WORDS);
    let halt = held(cx, &third, 93).expect("held again");
    assert!(halt.refused.as_deref().is_some_and(|said| said.contains("is gone")), "{halt:?}");
    ask(cx, &third, 93, IsolationChoice::Retry);
    ask(cx, &third, 93, IsolationChoice::GoOn);
    assert_eq!((front(cx, &third), worktrees(&app), folder.exists()), ((93, Some(app.clone())), 2, false), "nothing was made, nothing was removed and the folder was not made again");
    assert_eq!(git(&app, &["for-each-ref", "--format=%(refname:short)", "refs/heads"]), before, "no branch was made");
    // The person lets go: the Worktree that git lists is left as it is, and the making is not found again.
    ask(cx, &third, 93, IsolationChoice::Cancel);
    assert!(held(cx, &third, 93).is_none() && soon(|| records(&app) == 0), "let go of");
    assert_eq!(worktrees(&app), 2, "git still lists the Worktree whose folder was removed: it is not taken away");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_cancel_on_a_making_that_was_found_again_keeps_the_worktree_and_no_window_after_it_finds_the_making(cx: &mut TestAppContext) {
    let command = stops_until_ready();
    let (dir, app, tasks, first, folder) = held_once(cx, "recover-cancel", 91, &command);
    let second = begin_again(cx, first, &app, &tasks, 92, &command, WORDS);
    assert!(held(cx, &second, 92).is_some(), "found again");
    ask(cx, &second, 92, IsolationChoice::Cancel);
    let said = chip(cx, &second, 92).expect("the chip is there");
    assert!(said.making.is_none(), "back in the field, with the words in it: {said:?}");
    assert!(soon(|| records(&app) == 0), "the record is taken away");
    assert_eq!((folder.is_dir(), worktrees(&app), runs(&folder)), (true, 2, Some(1)), "the Worktree is kept as it was, and nothing ran");
    // A press that comes after the let-go finds nothing to do.
    for choice in [IsolationChoice::Retry, IsolationChoice::GoOn, IsolationChoice::Cancel] {
        ask(cx, &second, 92, choice);
    }
    assert_eq!((front(cx, &second).0, runs(&folder), worktrees(&app)), (92, Some(1), 2));
    // The words are still in the field, and a window after this one does not find a making that nobody holds.
    let third = begin_again(cx, second, &app, &tasks, 93, &command, WORDS);
    assert!(chip(cx, &third, 93).is_some_and(|said| said.making.is_none()), "nothing is held for it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_pane_closed_while_a_retry_of_a_found_making_is_at_work_lets_go_of_it_and_keeps_the_worktree(cx: &mut TestAppContext) {
    let command = stops_until_ready();
    let (dir, app, tasks, first, folder) = held_once(cx, "recover-closed", 91, &command);
    let second = begin_again(cx, first, &app, &tasks, 92, &command, WORDS);
    assert!(held(cx, &second, 92).is_some(), "found again");
    std::fs::write(folder.join("ready.txt"), "yes").expect("a file in the Worktree");
    // The press and the closing of the pane come before the step has run: it is asked to stop, and what comes of it, nobody holds the making.
    let (_, handle, workspace) = &second;
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.isolation_choose(92, IsolationChoice::Retry, window, cx);
                ws.isolation_forget(92, cx);
                assert!(ws.isolation_for(92).is_none(), "nothing is kept for a pane that is gone");
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    assert!(soon(|| records(&app) == 0), "the record of a making that nobody holds is taken away");
    assert_eq!((folder.is_dir(), worktrees(&app)), (true, 2), "the Worktree is kept, and no second one was made");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_found_making_is_held_only_for_a_thread_that_still_holds_its_words_in_its_room_and_only_once(cx: &mut TestAppContext) {
    let command = stops_until_ready();
    let (dir, app, tasks, first, _folder) = held_once(cx, "recover-stale", 91, &command);
    // A window whose Thread holds nothing: the making is not offered to it, and asks nothing of the folder beyond what a look always does.
    let second = begin_again(cx, first, &app, &tasks, 92, &command, "");
    assert!(held(cx, &second, 92).is_none() && records(&app) == 1, "no words, so nothing is held for the Thread, and the making is kept");
    // What a scan came to is handed over after the field was written over, or while it holds other words: the making is not held for those words.
    let found = checked_in(&app, &[WORDS.to_string()], Some(command.as_str()));
    assert_eq!(found.len(), 1, "the scan finds it for the words that it is asked for");
    let hand_over = |cx: &mut TestAppContext| cx.update(|cx| second.2.update(cx, |ws, cx| ws.isolation_found(&app, found.clone(), cx)));
    hand_over(cx);
    assert!(held(cx, &second, 92).is_none(), "an empty field holds no words");
    write(cx, &second, 92, "something else entirely");
    hand_over(cx);
    assert!(held(cx, &second, 92).is_none(), "other words are not the words of the making");
    // The words are back: the making is held for the Thread, and a second hand-over of the same result changes nothing.
    write(cx, &second, 92, &format!("  {WORDS}\n"));
    hand_over(cx);
    let halt = held(cx, &second, 92).expect("held for the Thread that holds the words, whatever blanks surround them");
    hand_over(cx);
    assert_eq!(held(cx, &second, 92), Some(halt), "the same making is not held twice");
    // The pane is closed, and a result that comes after it holds nothing: closing the Thread that holds a making lets go of it, and the Worktree is kept.
    cx.update(|cx| second.2.update(cx, |ws, cx| ws.isolation_forget(92, cx)));
    hand_over(cx);
    assert!(held(cx, &second, 92).is_none(), "a pane that is gone holds no making");
    assert!(soon(|| records(&app) == 0), "the making that was held for the pane that is closed is let go of with it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn two_makings_of_the_same_words_are_held_for_one_thread_each_and_the_next_when_that_is_let_go(cx: &mut TestAppContext) {
    let command = stops_until_ready();
    let dir = world("recover-twice");
    let app = repo(&dir.join("app"));
    let tasks = dir.join("tasks");
    // Two Threads of a window press the same words, and each making is held, in a Worktree of its own.
    let first = scene_of(cx, &[91, 92], &app, &tasks);
    config_says(cx, &first, &command);
    for pane in [91, 92] {
        write(cx, &first, pane, WORDS);
        make(cx, &first, pane);
    }
    assert_eq!((worktrees(&app), records(&app)), (3, 2), "two Worktrees, two records");
    // A window with one Thread that holds the words is given one of them, and the other is left where it is.
    let second = begin_again(cx, first, &app, &tasks, 93, &command, WORDS);
    assert!(held(cx, &second, 93).is_some(), "one making is held for the Thread");
    assert_eq!(records(&app), 2, "and the other is kept");
    ask(cx, &second, 93, IsolationChoice::Cancel);
    assert!(soon(|| records(&app) == 1), "the one that was let go of is gone");
    // The next window is offered the one that is left.
    let third = begin_again(cx, second, &app, &tasks, 94, &command, WORDS);
    assert!(held(cx, &third, 94).is_some(), "the making that is left is held for the Thread that holds the words");
    assert_eq!((worktrees(&app), records(&app)), (3, 1), "nothing was made and nothing was removed");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_making_found_again_and_the_making_of_another_thread_go_on_side_by_side_each_in_a_worktree_of_its_own(cx: &mut TestAppContext) {
    // The step stops where `ready.txt` is not, but not in a Worktree that is called after the other Thread's words.
    let command = counting("echo nope; case \"$(pwd)\" in *the-other-thing) true;; *) test -f ready.txt;; esac");
    let (dir, app, tasks, first, folder) = held_once(cx, "recover-side", 91, &command);
    drop(first);
    super::super::halt::begin_again();
    // The window is opened again with two Threads: the one in front holds other words, and the one beside it the words of the making that was held. Both hold them from the first, as the Threads
    // of a window do that restores what its fields held (`put`, not `write`): the look at the folder, which the Threads ask for when they are drawn, is not to be over before the second is written.
    let second = scene_of(cx, &[92, 93], &app, &tasks);
    config_says(cx, &second, &command);
    put(cx, &second, 92, "the other thing");
    put(cx, &second, 93, WORDS);
    ask(cx, &second, 92, IsolationChoice::Look);
    ask(cx, &second, 93, IsolationChoice::Look);
    assert!(held(cx, &second, 92).is_none() && held(cx, &second, 93).is_some(), "the making is held for the Thread that holds its words, whichever Thread is in front");
    // The other Thread makes a Worktree of its own while the making that was found waits, and the mended step of the found one is run in the same breath.
    ask(cx, &second, 92, IsolationChoice::Worktree);
    std::fs::write(folder.join("ready.txt"), "yes").expect("a file in the Worktree");
    let (_, handle, workspace) = &second;
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.isolation_choose(92, IsolationChoice::Make { words: "the other thing".into(), files: Vec::new() }, window, cx);
                ws.isolation_choose(93, IsolationChoice::Retry, window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    assert_eq!(worktrees(&app), 3, "the other Thread has a Worktree of its own beside the one that was held");
    let listed = git(&app, &["worktree", "list", "--porcelain"]);
    let other = listed.lines().filter_map(|line| line.strip_prefix("worktree ")).map(PathBuf::from).find(|path| path.ends_with("the-other-thing")).expect("a Worktree for the other words");
    assert_eq!((runs(&other), runs(&folder)), (Some(1), Some(2)), "each step ran in its own folder, the one that was held once more and the other once");
    assert!(held(cx, &second, 93).is_some_and(|halt| !halt.failed), "the one that was held is mended, and waits for Continue");
    assert_eq!(records(&app), 1, "and it is the only one that is kept: the other making went well");
    ask(cx, &second, 93, IsolationChoice::GoOn);
    assert!(soon(|| records(&app) == 0), "nobody holds a making now");
    assert_eq!((worktrees(&app), runs(&folder), runs(&other)), (3, Some(2), Some(1)), "nothing was made or run again");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_making_that_git_stopped_on_is_held_again_and_goes_on_in_the_worktree_that_it_left_and_makes_no_second_one(cx: &mut TestAppContext) {
    let Some((dir, app, record, tasks)) = failing_project("recover-git") else { return };
    let before = super::git_resume::branches(&app);
    let first = scene(cx, 95, &app, &tasks);
    write(cx, &first, 95, WORDS);
    let Some(_) = first_press(cx, &first, 95, "recover-git") else { return };
    let (left, room) = (worktree_of(&app), git(&app, &["rev-parse", "feature/room"]));
    assert_eq!(records(&app), 1, "the making that git stopped is kept with the Worktree that it left");

    let second = begin_again(cx, first, &app, &tasks, 96, "", WORDS);
    let halt = stopped(cx, &second, 96).expect("the making that git stopped is held again, for the Thread that holds its words");
    assert!(halt.retry && halt.failed && halt.refused.is_none() && !halt.busy, "{halt:?}");
    assert_eq!((worktrees(&app), hook_runs(&record), front(cx, &second).0), (2, 1, 96), "finding it made nothing, ran no hook and did not move the Thread");

    // Retry goes on in the Worktree that git left, as it stands, from the commit that was chosen: no second Worktree and no second branch, and the hook that failed is not run again.
    ask(cx, &second, 96, IsolationChoice::Retry);
    let (pane, folder) = front(cx, &second);
    assert_ne!(pane, 96, "the Thread went on in a pane of its own");
    assert_eq!(folder.as_deref(), Some(left.as_path()), "in the Worktree that git made");
    assert_eq!((worktrees(&app), super::git_resume::branches(&app).len(), hook_runs(&record)), (2, before.len() + 1, 1), "no second Worktree, no second branch and no second run of the hook");
    assert_eq!(git(&left, &["rev-parse", "HEAD"]), room, "still on the commit that was chosen");
    assert!(soon(|| records(&app) == 0), "nobody holds the making now, and its record is gone");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_making_that_git_stopped_on_is_refused_where_the_worktree_it_left_has_moved_and_no_other_is_made_in_its_place(cx: &mut TestAppContext) {
    let Some((dir, app, record, tasks)) = failing_project("recover-git-moved") else { return };
    let before = super::git_resume::branches(&app);
    let first = scene(cx, 97, &app, &tasks);
    write(cx, &first, 97, WORDS);
    let Some(_) = first_press(cx, &first, 97, "recover-git-moved") else { return };
    let left = worktree_of(&app);
    // A person has worked in the Worktree that was left, on another branch.
    switch_without_hooks(&dir, &left, "elsewhere");

    let second = begin_again(cx, first, &app, &tasks, 98, "", WORDS);
    let halt = stopped(cx, &second, 98).expect("held again, with the reason on the card");
    assert!(!halt.retry && halt.refused.as_deref().is_some_and(|said| said.contains("another branch")), "Retry is not offered where it would make another Worktree in the place of the one that was left: {halt:?}");
    // A press that comes anyway makes nothing: not the Worktree afresh, and not a second one beside the one that was left.
    ask(cx, &second, 98, IsolationChoice::Retry);
    assert_eq!((worktrees(&app), super::git_resume::branches(&app).len(), hook_runs(&record), front(cx, &second).0), (2, before.len() + 2, 1, 98), "{:?}", super::git_resume::branches(&app));
    assert!(stopped(cx, &second, 98).is_some(), "and the making is still held");
    // Cancel lets go with the words in the field: the Worktree is as the person has it, and the making is not found again.
    ask(cx, &second, 98, IsolationChoice::Cancel);
    assert!(stopped(cx, &second, 98).is_none() && soon(|| records(&app) == 0));
    assert_eq!(git(&left, &["symbolic-ref", "--short", "HEAD"]), "elsewhere", "their Worktree is as they left it");
    let _ = std::fs::remove_dir_all(&dir);
}
