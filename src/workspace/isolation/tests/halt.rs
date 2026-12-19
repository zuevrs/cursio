//! A Worktree whose command stopped before its end (`isolation/halt.rs`): the making is held and the Thread does not go on by itself. The Worktree is made and stays; Retry runs the one
//! step again only in the same folder, with the same line and where nothing has moved, and a second press while it runs does nothing; Continue goes on in the Worktree only where the
//! folder is still the Worktree of the task; Terminal opens a shell in it; Cancel lets go and keeps it. The project's own folder is never run in or gone on in, whatever has happened to
//! the Worktree. The scene and its helpers are those of `tests.rs`, the Worktrees are made by the real git in repositories of the test's own, and the command is a shell line of the
//! test's own that keeps a count of how often it ran (the stand-in for a project's setup: nothing else is started).

use super::*;
use crate::chat_ui::IsolationHalt;
use std::cell::RefCell;
use std::rc::Rc;

/// What the window says in its line, as it is told.
fn told(cx: &mut TestAppContext, scene: &Scene) -> Rc<RefCell<Vec<String>>> {
    let told = Rc::new(RefCell::new(Vec::new()));
    let sink = told.clone();
    cx.update(|cx| {
        cx.subscribe(&scene.2, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                sink.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    told
}

/// The config of the window says this command for a new Worktree.
pub(super) fn config_says(cx: &mut TestAppContext, scene: &Scene, command: &str) {
    cx.update(|cx| scene.2.update(cx, |ws, _| ws.config.worktree_made_command = Some(command.to_string())));
}

/// The first message of a Thread in `pane` that chose `New worktree`.
pub(super) fn make(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) {
    ask(cx, scene, pane, IsolationChoice::Look);
    ask(cx, scene, pane, IsolationChoice::Worktree);
    ask(cx, scene, pane, IsolationChoice::Make { words: "fix the build".into(), files: Vec::new() });
}

/// What the Thread in `pane` is told of its held making.
pub(super) fn held(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Option<IsolationHalt> {
    chip(cx, scene, pane)?.making?.halt
}

/// The folder of the Worktree that was made for the project at `app`: the second of the worktrees git lists.
pub(super) fn worktree_of(app: &Path) -> PathBuf {
    let listed = git(app, &["worktree", "list", "--porcelain"]);
    let path = listed.lines().filter_map(|line| line.strip_prefix("worktree ")).nth(1).expect("a Worktree was made");
    PathBuf::from(path)
}

/// How often the command ran: a line of `runs.txt` in `folder` for each time. None where there is no such file.
pub(super) fn runs(folder: &Path) -> Option<usize> {
    std::fs::read_to_string(folder.join("runs.txt")).ok().map(|text| text.lines().count())
}

/// The command that counts its runs and ends as `ending` says.
pub(super) fn counting(ending: &str) -> String {
    format!("echo run >> runs.txt; {ending}")
}

fn tabs(cx: &mut TestAppContext, scene: &Scene) -> usize {
    cx.update(|cx| scene.2.read(cx).tabs.len())
}

/// Two presses of the same choice in one breath: the second is heard before the first has been answered, as a double click is.
fn ask_twice(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, choice: IsolationChoice) {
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

#[cfg(unix)]
#[gpui_kit::test]
fn a_command_that_stops_holds_the_making_with_the_worktree_kept_and_the_thread_goes_on_only_when_it_is_told_to(cx: &mut TestAppContext) {
    let dir = world("halt-holds");
    let app = repo(&dir.join("app"));
    let tasks = dir.join("tasks");
    let scene = scene(cx, 81, &app, &tasks);
    let said = told(cx, &scene);
    config_says(cx, &scene, &counting("echo nope; exit 3"));
    make(cx, &scene, 81);

    let folder = worktree_of(&app);
    assert!(folder.starts_with(&tasks) && folder.join(".git").exists(), "the Worktree is made and kept: {}", folder.display());
    assert_eq!(front(cx, &scene).0, 81, "the Thread stays in the pane it was in, and does not go on by itself");
    let halt = held(cx, &scene, 81).expect("the making is held, and the Thread is told so");
    assert!(halt.failed && halt.retry && !halt.busy, "a step failed and can be run again: {halt:?}");
    assert!(halt.words.starts_with("Your command for a new Worktree stopped after ") && halt.words.contains("exited with code 3"), "which step and how it ended: {}", halt.words);
    assert!(halt.command.contains("exit 3") && !halt.words.contains("exit 3"), "the line that was run stands in the field and not in the sentence: {halt:?}");
    assert!(halt.output.iter().any(|line| line == "nope"), "the end of what it said is shown: {:?}", halt.output);
    assert!(said.borrow().iter().any(|words| words.contains("Your command for a new Worktree failed (")), "the line of the window says it as well: {:?}", said.borrow());
    assert_eq!(runs(&folder), Some(1));
    assert!(git(&app, &["status", "--porcelain"]).is_empty() && runs(&app).is_none(), "the project's own folder is as it was");

    // The first message pressed again while the making is held makes nothing: not a second Worktree, not a second making.
    ask(cx, &scene, 81, IsolationChoice::Make { words: "fix the build".into(), files: Vec::new() });
    ask_twice(cx, &scene, 81, IsolationChoice::Worktree);
    assert_eq!(git(&app, &["worktree", "list", "--porcelain"]).matches("worktree ").count(), 2, "the project and one Worktree");
    assert!(held(cx, &scene, 81).is_some() && front(cx, &scene).0 == 81, "still held, still in place");
    assert_eq!(runs(&folder), Some(1), "nothing ran again");

    // Continue is the person's word: the Thread goes on in the Worktree, and what failed stays told.
    ask(cx, &scene, 81, IsolationChoice::GoOn);
    let (pane, there) = front(cx, &scene);
    assert!(pane != 81 && there.as_deref() == Some(folder.as_path()), "the Thread went on in the Worktree: {pane} {there:?}");
    assert!(said.borrow().iter().filter(|words| words.contains("Your command for a new Worktree failed (")).count() >= 1);
    // A Continue that comes after it was taken finds no making: nothing happens a second time.
    ask(cx, &scene, 81, IsolationChoice::GoOn);
    assert_eq!(front(cx, &scene).0, pane, "a second Continue does nothing");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[gpui_kit::test]
fn retry_runs_only_the_failed_step_again_in_the_same_folder_once_for_two_presses_and_the_thread_still_waits_for_continue(cx: &mut TestAppContext) {
    let dir = world("halt-retry");
    let app = repo(&dir.join("app"));
    let scene = scene(cx, 82, &app, &dir.join("tasks"));
    config_says(cx, &scene, &counting("test -f ready.txt"));
    make(cx, &scene, 82);
    let folder = worktree_of(&app);
    assert_eq!(runs(&folder), Some(1));
    assert!(held(cx, &scene, 82).is_some_and(|halt| halt.failed && halt.retry));

    // The person mended what stopped it, and presses Retry twice at once: the command ran one more time, in the same folder, and nowhere else.
    std::fs::write(folder.join("ready.txt"), "yes").expect("a file in the Worktree");
    ask_twice(cx, &scene, 82, IsolationChoice::Retry);
    assert_eq!(runs(&folder), Some(2), "two presses were one run");
    assert!(runs(&app).is_none(), "the project's own folder ran nothing");
    let halt = held(cx, &scene, 82).expect("the making is still held after the step ended well");
    assert!(!halt.failed && !halt.retry && !halt.busy && halt.words.contains("second try"), "{halt:?}");
    assert_eq!(front(cx, &scene).0, 82, "it did not go on by itself");

    // Nothing is left to run again: a Retry now runs nothing, and says so when it is asked to.
    ask(cx, &scene, 82, IsolationChoice::Retry);
    assert_eq!(runs(&folder), Some(2));
    ask(cx, &scene, 82, IsolationChoice::GoOn);
    assert_eq!(front(cx, &scene).1.as_deref(), Some(folder.as_path()), "Continue goes on in the same Worktree");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_step_that_fails_again_says_what_it_says_now_and_stays_held(cx: &mut TestAppContext) {
    let dir = world("halt-again");
    let app = repo(&dir.join("app"));
    let scene = scene(cx, 83, &app, &dir.join("tasks"));
    config_says(cx, &scene, &counting("echo \"still no\" >&2; exit 4"));
    make(cx, &scene, 83);
    let folder = worktree_of(&app);
    let first = held(cx, &scene, 83).expect("held");
    assert!(first.output.iter().any(|line| line == "still no") && first.words.contains("exited with code 4"), "{first:?}");
    ask(cx, &scene, 83, IsolationChoice::Retry);
    assert_eq!(runs(&folder), Some(2), "it ran once more");
    let second = held(cx, &scene, 83).expect("still held");
    assert!(second.failed && second.retry && second.output.iter().any(|line| line == "still no"), "{second:?}");
    assert_eq!(front(cx, &scene).0, 83);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What a press that is refused leaves: the refusal in words, how often the command ran in the Worktree (None where it has no file or no folder), where the Thread is, and whether the
/// project's own folder ran anything.
struct Refused {
    words: String,
    runs: Option<usize>,
    pane: PaneId,
    in_the_project: bool,
}

/// A making that is held at a command that counts its runs; `tweak` changes what stands under it (`app`, the folder of the Worktree), and Retry is pressed.
#[cfg(unix)]
fn refused_after(cx: &mut TestAppContext, name: &str, pane: PaneId, choice: IsolationChoice, tweak: impl FnOnce(&mut TestAppContext, &Scene, &Path, &Path)) -> Refused {
    let dir = world(name);
    let app = repo(&dir.join("app"));
    let scene = scene(cx, pane, &app, &dir.join("tasks"));
    config_says(cx, &scene, &counting("exit 2"));
    make(cx, &scene, pane);
    let folder = worktree_of(&app);
    assert_eq!(runs(&folder), Some(1));
    tweak(cx, &scene, &app, &folder);
    ask(cx, &scene, pane, choice);
    let words = held(cx, &scene, pane).and_then(|halt| halt.refused).unwrap_or_default();
    let found = Refused { words, runs: runs(&folder), pane: front(cx, &scene).0, in_the_project: runs(&app).is_some() };
    let _ = std::fs::remove_dir_all(&dir);
    found
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_retry_is_refused_and_runs_nothing_where_the_line_the_commit_the_branch_or_the_folder_is_not_what_it_was(cx: &mut TestAppContext) {
    let line = refused_after(cx, "halt-line", 84, IsolationChoice::Retry, |cx, scene, _, _| config_says(cx, scene, &counting("echo other; exit 2")));
    assert!(line.words.contains("not the one that failed") && line.runs == Some(1) && line.pane == 84 && !line.in_the_project, "the line changed: {}", line.words);

    let commit = refused_after(cx, "halt-commit", 85, IsolationChoice::Retry, |_, _, _, folder| {
        git(folder, &["commit", "-q", "--allow-empty", "-m", "moved"]);
    });
    assert!(commit.words.contains("another commit") && commit.runs == Some(1) && commit.pane == 85 && !commit.in_the_project, "the commit moved: {}", commit.words);

    let branch = refused_after(cx, "halt-branch", 86, IsolationChoice::Retry, |_, _, _, folder| {
        git(folder, &["switch", "-q", "-c", "elsewhere"]);
    });
    assert!(branch.words.contains("another branch") && branch.runs == Some(1) && branch.pane == 86 && !branch.in_the_project, "the branch changed: {}", branch.words);

    let gone = refused_after(cx, "halt-gone", 87, IsolationChoice::Retry, |_, _, _, folder| {
        std::fs::remove_dir_all(folder).expect("the folder is removed by the test");
    });
    assert!(gone.words.contains("folder of the Worktree is gone") && gone.words.contains("project's own folder is not used"), "the folder is gone: {}", gone.words);
    assert!(gone.runs.is_none() && gone.pane == 87 && !gone.in_the_project, "nothing ran, in the Worktree or in the project: {:?} {} {}", gone.runs, gone.pane, gone.in_the_project);
}

#[cfg(unix)]
#[gpui_kit::test]
fn continue_goes_on_only_in_a_folder_that_is_still_the_worktree_of_the_task_and_never_in_the_project(cx: &mut TestAppContext) {
    // The folder is gone: git still lists it, and the Thread does not go on, in it or in the project's folder.
    let gone = refused_after(cx, "halt-continue-gone", 88, IsolationChoice::GoOn, |_, _, _, folder| {
        std::fs::remove_dir_all(folder).expect("the folder is removed by the test");
    });
    assert!(gone.words.contains("no whole Worktree") && gone.words.contains("cannot go on"), "{}", gone.words);
    assert!(gone.pane == 88 && !gone.in_the_project, "the Thread is where it was: {} {}", gone.pane, gone.in_the_project);

    // Another branch is checked out in it: it is not the Worktree of the task any more.
    let moved = refused_after(cx, "halt-continue-branch", 89, IsolationChoice::GoOn, |_, _, _, folder| {
        git(folder, &["switch", "-q", "-c", "elsewhere"]);
    });
    assert!(moved.words.contains("it is on elsewhere") && moved.pane == 89, "{} {}", moved.words, moved.pane);

    // The folder is there but is no Worktree: a plain folder in its place.
    let plain = refused_after(cx, "halt-continue-plain", 90, IsolationChoice::GoOn, |_, _, _, folder| {
        std::fs::remove_dir_all(folder).expect("the folder is removed by the test");
        std::fs::create_dir_all(folder).expect("a plain folder in its place");
    });
    assert!(plain.words.contains("no whole Worktree") && plain.pane == 90 && !plain.in_the_project, "{} {}", plain.words, plain.pane);
}

#[cfg(unix)]
#[gpui_kit::test]
fn cancel_lets_go_of_a_held_making_and_keeps_the_worktree_and_terminal_opens_a_tab_in_it(cx: &mut TestAppContext) {
    let dir = world("halt-cancel");
    let app = repo(&dir.join("app"));
    let scene = scene(cx, 91, &app, &dir.join("tasks"));
    let said = told(cx, &scene);
    config_says(cx, &scene, &counting("exit 2"));
    make(cx, &scene, 91);
    let folder = worktree_of(&app);
    let before = tabs(cx, &scene);

    // Terminal: a shell of its own in the Worktree, and the making stays held.
    ask(cx, &scene, 91, IsolationChoice::Terminal);
    assert_eq!(tabs(cx, &scene), before + 1, "a tab was opened");
    assert_eq!(front(cx, &scene).1.as_deref(), Some(folder.as_path()), "in the folder of the Worktree");
    assert!(held(cx, &scene, 91).is_some(), "the making is still held");
    // The folder is gone: no shell is opened in its place, which would be a shell in the project.
    std::fs::remove_dir_all(&folder).expect("the folder is removed by the test");
    let now = tabs(cx, &scene);
    ask(cx, &scene, 91, IsolationChoice::Terminal);
    assert_eq!(tabs(cx, &scene), now, "no tab for a folder that is gone");
    assert!(held(cx, &scene, 91).and_then(|halt| halt.refused).is_some(), "and it says why");

    // Cancel: nothing is removed, and the line says that the Worktree is still there. The Thread has no making.
    ask(cx, &scene, 91, IsolationChoice::Cancel);
    assert!(chip(cx, &scene, 91).is_some_and(|said| said.making.is_none()), "the making is let go of");
    assert!(said.borrow().iter().any(|words| words == crate::workspace::tasks::CANCELLED), "the line says the Worktree is still there: {:?}", said.borrow());
    assert!(app.exists() && git(&app, &["worktree", "list", "--porcelain"]).matches("worktree ").count() == 2, "git still lists the Worktree: nothing was removed");
    let _ = std::fs::remove_dir_all(&dir);
}
