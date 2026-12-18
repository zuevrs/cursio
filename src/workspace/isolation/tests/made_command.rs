//! The command that the person gave for a new Worktree (`worktree_made_command`) in the window's New worktree: the window makes the worktree, runs the command in the new folder (after the
//! project's own setup, if it has one: `worktree::own_command_tests`), and only then does the Thread go on in it. A command that does not end well is told in a line and the Thread goes on all
//! the same. The scene and its helpers are those of `tests.rs`; the command writes the word `ran` to a file, which every shell that a computer starts a setup with says in one way
//! when there is a space before the `>` (`echo ran>file` is `echo` given the word `ran>file` to PowerShell, which writes nothing: `worktree::own_command_tests`).

use super::*;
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
fn config_says(cx: &mut TestAppContext, scene: &Scene, command: &str) {
    cx.update(|cx| scene.2.update(cx, |ws, _| ws.config.worktree_made_command = Some(command.to_string())));
}

/// The first message of a Thread in `pane` that chose `New worktree`.
fn make(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) {
    ask(cx, scene, pane, IsolationChoice::Look);
    ask(cx, scene, pane, IsolationChoice::Worktree);
    ask(cx, scene, pane, IsolationChoice::Make { words: "fix the build".into(), files: Vec::new() });
}

#[gpui_kit::test]
fn the_command_of_the_config_runs_in_the_new_worktree_before_the_thread_goes_on_in_it_and_says_nothing_when_it_ends_well(cx: &mut TestAppContext) {
    let dir = world("made-command");
    let app = repo(&dir.join("app"));
    let tasks = dir.join("tasks");
    let scene = scene(cx, 77, &app, &tasks);
    let said = told(cx, &scene);
    config_says(cx, &scene, "echo ran > own.txt");
    make(cx, &scene, 77);
    let (pane, folder) = front(cx, &scene);
    let folder = folder.expect("the new Thread has a folder");
    assert_ne!(pane, 77, "the Thread went on in a pane of its own");
    assert!(folder.starts_with(&tasks) && folder.join("own.txt").is_file(), "the command ran in the new worktree: {}", folder.display());
    assert!(said.borrow().is_empty(), "a command that ends well is not told: {:?}", said.borrow());
    let _ = std::fs::remove_dir_all(&dir);
}

// Mended to the new fact: a command that does not end well holds the making (`isolation/halt.rs`), and the Thread goes on in the worktree when Continue is pressed; it used to go on by
// itself. The line that tells it, with its log, is the same.
#[gpui_kit::test]
fn a_command_that_does_not_end_well_is_told_with_its_log_and_the_thread_goes_on_in_the_worktree_when_it_is_told_to(cx: &mut TestAppContext) {
    let dir = world("made-command-fails");
    let app = repo(&dir.join("app"));
    let tasks = dir.join("tasks");
    let scene = scene(cx, 78, &app, &tasks);
    let said = told(cx, &scene);
    config_says(cx, &scene, "exit 3");
    make(cx, &scene, 78);
    assert_eq!(front(cx, &scene).0, 78, "the making is held: the Thread has not gone on by itself");
    ask(cx, &scene, 78, IsolationChoice::GoOn);
    let (pane, folder) = front(cx, &scene);
    let folder = folder.expect("the new Thread has a folder");
    assert!(pane != 78 && folder.starts_with(&tasks) && folder.join(".git").exists(), "the worktree is made and the Thread is in it: {}", folder.display());
    let words = said.borrow().join("\n");
    assert!(words.contains("Your command for a new Worktree failed (exit 3: ") && words.contains("Its output is in "), "{words}");
    let _ = std::fs::remove_dir_all(&dir);
}
