//! Archive Task ends what works in the folder BEFORE it asks git to take the folder away (`b218`). The question promises that an agent that
//! is working in the task "will be stopped"; git removed the folder first and the panes were closed after, so a program that still wrote
//! into it could make `git worktree remove` fail on a folder that was not empty, or leave one half taken away under an agent that was alive.
//! The ORDER is what is read here, in a window of GPUI's test platform: the removal is the background executor's, which a test runs when it
//! parks, so at the moment the press has come back the panes are closed and the folder is still there. The effect (a writer that makes git
//! fail) is not run.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::cell::RefCell;
use std::process::Command;
use std::rc::Rc;

/// The pane that stands in the project, and the one that stands in the task.
const IN_PROJECT: PaneId = 40;
const IN_TASK: PaneId = 41;

/// Runs git for the test's own setup: nobody in particular, with no hooks and no signing of whoever runs the tests.
fn git(dir: &Path, args: &[&str]) -> String {
    let mut command = Command::new("git");
    crate::testkit::git::hermetic(&mut command)
        .current_dir(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "init.defaultBranch=main", "-c", "core.hooksPath=/dev/null"])
        .args(args);
    let said = command.output().expect("git runs");
    assert!(said.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&said.stderr));
    String::from_utf8_lossy(&said.stdout).trim().to_string()
}

/// A project on `main` with one commit, and a task of Cursio's in it, `fix`: a linked worktree on the branch `cursio/fix`, which has nothing
/// that `main` has not, so that nothing is lost and the plain button is the one that is there. Gives the project's folder and the task's.
fn project_with_task(base: &Path) -> (PathBuf, PathBuf) {
    git(base, &["init", "-q", "-b", "main", "project"]);
    let project = crate::os_fs::canonical(base.join("project")).expect("the project");
    git(&project, &["commit", "-q", "--allow-empty", "-m", "start"]);
    let task = base.join("project-worktrees").join("fix");
    git(&project, &["worktree", "add", "-q", "-b", "cursio/fix", &task.display().to_string()]);
    (project, crate::os_fs::canonical(&task).expect("the task"))
}

/// A window with a tab in the project and a tab in the task (the one in front), and what the window said in a line at its foot.
struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
    told: Rc<RefCell<Vec<String>>>,
}

fn opened(cx: &mut TestAppContext, project: &Path, task: &Path) -> Opened {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[IN_PROJECT], "project", window, cx);
        tab_of(&mut ws, &[IN_TASK], "fix", window, cx);
        ws.active = 1;
        ws
    });
    let told = Rc::new(RefCell::new(Vec::new()));
    let sink = told.clone();
    cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                sink.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    handle
        .update(cx, |_, _, cx| {
            workspace.update(cx, |ws, cx| {
                ws.panes[&IN_PROJECT].terminal.update(cx, |terminal, _| terminal.cwd = Some(project.to_path_buf()));
                ws.panes[&IN_TASK].terminal.update(cx, |terminal, _| terminal.cwd = Some(task.to_path_buf()));
            })
        })
        .expect("the window is open");
    Opened { _guard: guard, handle, workspace, told }
}

/// The question is asked from the tab in the task, and git has said how the task stands.
fn ask(cx: &mut TestAppContext, window: &Opened) {
    window.handle.update(cx, |_, window_, cx| window.workspace.update(cx, |ws, cx| ws.open_archive_task(window_, cx))).expect("the window is open");
    cx.run_until_parked();
    let looked = cx.update(|cx| matches!(&window.workspace.read(cx).task, Some(Dialog::Archive(ask)) if matches!(ask.standing, Some(Ok(_)))));
    assert!(looked, "the question is open and git has looked at the task");
}

/// The plain button of the question, as the click on it does it: what the press itself does, and no more (the executor has not run).
fn press(cx: &mut TestAppContext, window: &Opened) {
    window.handle.update(cx, |_, window_, cx| window.workspace.update(cx, |ws, cx| ws.archive_task_now(false, window_, cx))).expect("the window is open");
}

/// The panes the window holds, and how many tabs.
fn panes_and_tabs(cx: &mut TestAppContext, window: &Opened) -> (Vec<PaneId>, usize) {
    cx.update(|cx| {
        let ws = window.workspace.read(cx);
        let mut panes: Vec<PaneId> = ws.panes.keys().copied().collect();
        panes.sort_unstable();
        (panes, ws.tabs.len())
    })
}

#[gpui_kit::test]
fn the_panes_of_the_task_are_closed_when_the_button_is_pressed_and_git_is_asked_for_the_folder_after(cx: &mut TestAppContext) {
    let base = Scratch::new("archive-order");
    let (project, task) = project_with_task(base.create());
    let window = opened(cx, &project, &task);
    ask(cx, &window);
    assert_eq!(panes_and_tabs(cx, &window), (vec![IN_PROJECT, IN_TASK], 2), "before the press both tabs are there");

    press(cx, &window);
    // The press has come back and git has not been asked: the removal is on the executor, which a test runs when it parks.
    assert_eq!(
        panes_and_tabs(cx, &window),
        (vec![IN_PROJECT], 1),
        "the pane that works in the task is still open when the press comes back, so git would be asked for a folder that an agent is working in"
    );
    assert!(task.exists(), "git has not been asked for the folder yet: the panes go first and the removal comes after them");

    cx.run_until_parked();
    assert!(!task.exists(), "then the folder is taken away");
    assert_eq!(panes_and_tabs(cx, &window), (vec![IN_PROJECT], 1), "the tab in the project is the one that is left");
    assert!(cx.update(|cx| window.workspace.read(cx).task.is_none()), "the question is put away");
    assert_eq!(
        window.told.borrow().last().map(String::as_str),
        Some("fix was archived, and its branch cursio/fix with it: it was merged."),
        "and the window says what became of the task and its branch, as it did"
    );
}

#[gpui_kit::test]
fn a_removal_that_git_refuses_leaves_the_question_with_its_words_and_its_button_and_the_tabs_stay_closed(cx: &mut TestAppContext) {
    let base = Scratch::new("archive-refused");
    let (project, task) = project_with_task(base.create());
    // A task that is locked is one that git is told to leave alone: the removal is refused, and nothing of it is taken away.
    git(&project, &["worktree", "lock", &task.display().to_string()]);
    let window = opened(cx, &project, &task);
    ask(cx, &window);

    press(cx, &window);
    cx.run_until_parked();
    assert!(task.exists(), "a task that git was told to keep is kept");
    assert_eq!(panes_and_tabs(cx, &window), (vec![IN_PROJECT], 1), "its tab was closed with the press and is not brought back by the refusal");
    let report = cx.update(|cx| window.workspace.read(cx).task_report(cx));
    assert!(report.starts_with("task archive: fix"), "the question for the task is still open: {report}");
    assert!(report.contains("problem: It is locked: unlock it with git first"), "it says why, in its words: {report}");
    assert!(report.contains("button: Archive and remove Worktree\n"), "and its button is there, not the one of a removal that is running: {report}");
    assert!(window.told.borrow().is_empty(), "nothing is said to have been archived: {:?}", window.told.borrow());
}

mod removed_command;
