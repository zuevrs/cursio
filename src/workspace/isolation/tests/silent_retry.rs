//! A Retry that is pressed while git cannot be asked (`isolation.rs`, `isolation/halt.rs`), on a making that was held after git stopped it or after a step of its setup failed. Git that does not
//! answer says nothing of the Worktree, so the card is told as that and never as a Worktree that moved: what the making said the first time stays on it, Retry stays offered, nothing is run, made
//! or taken away, the record of the making stands as it was kept, and the Retry that is pressed once git answers goes on in the same Worktree, once. Git is made unable to read its own config for
//! the time of the press, as a half-written file does. The repositories are the test's own and so are the hook and the setup line (a few lines of `sh` that count their runs); nothing else is started.

use super::git_resume::{branches, failing_project, first_press, runs as hook_runs, stopped, worktrees};
use super::halt::{config_says, counting, held, make, runs, worktree_of};
use super::recover::{records, soon};
use super::*;
use crate::worktree::halt::Drift;
use crate::worktree::halt::held::{Checked, Found, Held, Kind, found_in};

/// Makes git unable to read the config of the repository at `app`, as a half-written file does: every question that is asked of it ends with `fatal`. The text to put back.
fn silence(app: &Path) -> String {
    let config = app.join(".git/config");
    let kept = std::fs::read_to_string(&config).expect("the repository has a config");
    std::fs::write(&config, "[core\n").expect("a config that git cannot read is written");
    kept
}

/// Git can read its config again.
fn answer_again(app: &Path, kept: String) {
    std::fs::write(app.join(".git/config"), kept).expect("the config is put back");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_retry_while_git_cannot_be_asked_keeps_what_git_stopped_on_and_goes_on_in_that_worktree_once_it_can(cx: &mut TestAppContext) {
    let Some((dir, app, record, tasks)) = failing_project("silent-retry") else { return };
    let scene = scene(cx, 121, &app, &tasks);
    let Some(first) = first_press(cx, &scene, 121, "silent-retry") else { return };
    let (left, before, kept_record) = (worktree_of(&app), branches(&app), found_in(&app));
    assert!(first.refused.is_none() && kept_record.len() == 1, "the card says what git said and nothing else, and the record is kept: {first:?}");

    // Git cannot be asked, and Retry is pressed: the Worktree stays the one to go on in, with the card as it was and one more line that says git did not answer.
    let kept = silence(&app);
    ask(cx, &scene, 121, IsolationChoice::Retry);
    let halt = stopped(cx, &scene, 121).expect("the card that holds the making is still there");
    assert_eq!(halt.output, first.output, "what git said the first time stays as it was");
    assert!(halt.retry && halt.failed && !halt.busy && halt.refused.is_some(), "Retry is offered again, and the card says why nothing was made: {halt:?}");
    assert_eq!(front(cx, &scene), (121, Some(app.clone())), "the Thread did not move");
    answer_again(&app, kept);
    assert_eq!((worktrees(&app), branches(&app), hook_runs(&record), left.is_dir()), (2, before.clone(), 1, true), "nothing was made, run or taken away: {:?}", branches(&app));
    assert_eq!(found_in(&app), kept_record, "the record of the making stands as it was kept, with what git said");

    // Git answers: the Retry that comes goes on in the Worktree that git made, once, and makes no second one.
    ask(cx, &scene, 121, IsolationChoice::Retry);
    let (pane, folder) = front(cx, &scene);
    assert_ne!(pane, 121, "the Thread went on in a pane of its own");
    let folder = folder.expect("a folder");
    assert_eq!(folder.file_name(), left.file_name(), "in the Worktree that git made: {}", folder.display());
    assert_eq!((worktrees(&app), branches(&app), hook_runs(&record)), (2, before, 1), "no second Worktree and no second branch, and the hook that failed did not run again");
    assert!(soon(|| records(&app) == 0), "nobody holds the making now, and its record is gone");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_retry_of_a_failed_step_while_git_cannot_be_asked_runs_nothing_and_runs_that_step_once_when_it_can(cx: &mut TestAppContext) {
    let dir = world("silent-step");
    let app = repo(&dir.join("app"));
    let scene = scene(cx, 122, &app, &dir.join("tasks"));
    config_says(cx, &scene, &counting("test -f ready.txt"));
    make(cx, &scene, 122);
    let folder = worktree_of(&app);
    let first = held(cx, &scene, 122).expect("the making is held after the step failed");
    assert!(first.failed && first.retry && first.refused.is_none() && runs(&folder) == Some(1), "{first:?}");

    // The person mended what stopped it, but git cannot be asked, so nothing says that this folder is the one that the step failed in: nothing is run, and the card says so.
    std::fs::write(folder.join("ready.txt"), "yes").expect("a file in the Worktree");
    let kept = silence(&app);
    ask(cx, &scene, 122, IsolationChoice::Retry);
    let halt = held(cx, &scene, 122).expect("still held");
    assert_eq!(runs(&folder), Some(1), "the step was not run");
    assert_eq!((halt.command.as_str(), &halt.output), (first.command.as_str(), &first.output), "what the step said the first time stays as it was");
    assert!(halt.failed && halt.retry && !halt.busy && halt.refused.is_some(), "Retry is offered again, and the card says why nothing was run: {halt:?}");
    assert_eq!(front(cx, &scene).0, 122, "the Thread did not move");

    // Continue asks git as well: where it does not answer the Thread stays where it is, the making is still held, and Continue is pressed again once git answers.
    ask(cx, &scene, 122, IsolationChoice::GoOn);
    let halt = held(cx, &scene, 122).expect("still held");
    assert!(halt.failed && halt.retry && !halt.busy && halt.refused.is_some(), "the card says why the Thread did not go on, and Retry is still offered: {halt:?}");
    assert_eq!(front(cx, &scene).0, 122, "the Thread did not go on in a folder that git could not be asked about");

    // Git answers: the same Retry runs the one step, once, in the same folder, and the making still waits for Continue.
    answer_again(&app, kept);
    ask(cx, &scene, 122, IsolationChoice::Retry);
    assert_eq!(runs(&folder), Some(2), "the one step ran once more, in the same folder");
    assert!(runs(&app).is_none(), "the project's own folder ran nothing");
    let halt = held(cx, &scene, 122).expect("the making is still held after the step ended well");
    assert!(!halt.failed && !halt.retry && !halt.busy && halt.refused.is_none(), "{halt:?}");
    assert_eq!(front(cx, &scene).0, 122, "it did not go on by itself");

    // Continue is the person's word, and goes on in the Worktree.
    ask(cx, &scene, 122, IsolationChoice::GoOn);
    let (pane, there) = front(cx, &scene);
    assert!(pane != 122 && there.as_deref() == Some(folder.as_path()), "the Thread went on in the Worktree: {pane} {there:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_making_found_again_while_git_did_not_answer_is_held_for_a_retry_and_one_that_moved_is_not() {
    let dir = world("silent-found");
    let app = repo(&dir.join("app"));
    let project = crate::worktree::look(&app).expect("git looks at the repository");
    let main = app.display().to_string();
    let held = Held {
        version: 1,
        kind: Kind::Git,
        head: "2222222".to_string(),
        name: "fix".to_string(),
        branch: "cursio/fix".to_string(),
        path: dir.join("tasks/fix").display().to_string(),
        top: main.clone(),
        main,
        problem: "the post-checkout hook exited with code 1".to_string(),
        ..Held::default()
    };
    let shown = |moved: Option<Drift>| {
        let checked = Checked { found: Found { admin: dir.join("admin"), held: held.clone() }, moved, said: Vec::new() };
        crate::workspace::isolation::halt::Stopped::found(&checked, &project).shown()
    };

    let standing = shown(None);
    let silent = shown(Some(Drift::Silent));
    let gone = shown(Some(Drift::Project));
    assert!(standing.retry && standing.refused.is_none(), "a Worktree that stands is gone on in: {standing:?}");
    assert!(silent.retry && silent.failed && silent.git && silent.refused.is_some(), "git did not answer, so the making is held as it was kept and Retry asks again: {silent:?}");
    assert_eq!(silent.output, standing.output, "with what git said when it stopped the making");
    assert_eq!(silent.note, standing.note, "and the same Retry, which goes on in the Worktree that was made");
    assert!(!gone.retry && gone.refused.is_some() && gone.refused != silent.refused, "a Worktree that git says moved is not told as one that git did not answer: {gone:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
