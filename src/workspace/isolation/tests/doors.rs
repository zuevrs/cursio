//! The doors that ask for a task (`isolation/doors.rs`): each opens a new Thread in the folder in front with the chip on `New worktree`, gives it the words
//! and the name that were handed over, and says why where it cannot. The scene and its helpers are those of `tests.rs`.

use super::*;

/// What a door asks for: a new Thread for a task, with these words and this name. What the window answered, and the pane that is in front after it.
pub(super) fn door(cx: &mut TestAppContext, scene: &Scene, words: Option<&str>, name: Option<&str>) -> (Result<(), String>, PaneId) {
    let (_, handle, workspace) = scene;
    let answer = handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_task_thread(words, name, window, cx))).expect("the window is open");
    cx.run_until_parked();
    let pane = cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs[ws.active].focused
    });
    (answer, pane)
}

#[gpui_kit::test]
fn new_task_opens_a_thread_in_the_folder_in_front_with_the_chip_on_new_worktree_and_the_words_in_its_field(cx: &mut TestAppContext) {
    let dir = world("door");
    let app = repo(&dir.join("app"));
    let scene = scene(cx, 71, &app, &dir.join("tasks"));
    let (answer, pane) = door(cx, &scene, Some("fix the build"), Some("fix-build"));
    assert_eq!(answer, Ok(()));
    let (tabs, active) = cx.update(|cx| (scene.2.read(cx).tabs.len(), scene.2.read(cx).active));
    assert_eq!((tabs, active), (2, 1), "a new tab, in front");
    assert_ne!(pane, 71, "and its Thread is a pane of its own");
    let said = chip(cx, &scene, pane).expect("git looked at the folder at once, and it is a repository");
    assert!(said.worktree, "the chip is on New worktree: {said:?}");
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        assert_eq!(ws.panes[&pane].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).as_deref(), Some("fix the build"), "the words are in the field, to be read and sent");
        assert_eq!(ws.panes[&pane].terminal.read(cx).cwd.as_deref(), Some(app.as_path()), "the Thread is in the folder of the tab in front");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_folder_that_cannot_make_a_worktree_keeps_the_thread_in_it_and_says_so(cx: &mut TestAppContext) {
    let dir = world("door-no");
    let (plain, bare) = (dir.join("plain"), dir.join("bare"));
    std::fs::create_dir_all(&plain).expect("a folder");
    std::fs::create_dir_all(&bare).expect("a folder");
    git(&bare, &["init", "-q"]);
    for (pane, folder, says) in [(72, &plain, "not a git repository"), (73, &bare, "no commits yet")] {
        let scene = scene(cx, pane, folder, &dir.join("tasks"));
        let (answer, new) = door(cx, &scene, None, None);
        assert_eq!(answer, Ok(()), "the Thread opens all the same");
        assert_eq!(chip(cx, &scene, new), None, "{}: no worktree to choose", folder.display());
        let note = cx.update(|cx| scene.2.read(cx).panes[&new].note.as_ref().map(|note| note.text.clone()));
        assert!(note.as_deref().is_some_and(|text| text.contains(says) && text.contains("works in the folder")), "{}: {note:?}", folder.display());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_task_asked_for_in_a_window_of_another_computer_says_why_and_opens_nothing(cx: &mut TestAppContext) {
    let dir = world("door-far");
    let app = repo(&dir.join("app"));
    let scene = scene(cx, 74, &app, &dir.join("tasks"));
    cx.update(|cx| scene.2.update(cx, |ws, _| ws.machine = Some("studio-in-the-attic".to_string())));
    let (answer, pane) = door(cx, &scene, Some("fix the build"), None);
    assert!(answer.is_err_and(|why| why.contains("on another computer")), "the window says why");
    assert_eq!((pane, cx.update(|cx| scene.2.read(cx).tabs.len())), (74, 1), "and no tab was opened");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_name_that_something_handed_over_is_the_name_of_the_task_and_of_its_branch(cx: &mut TestAppContext) {
    let dir = world("door-name");
    let app = repo(&dir.join("app"));
    let tasks = dir.join("tasks");
    let scene = scene(cx, 75, &app, &tasks);
    let (answer, pane) = door(cx, &scene, Some("Fix issue 42"), Some("issue-42-fix"));
    assert_eq!(answer, Ok(()));
    ask(cx, &scene, pane, IsolationChoice::Make { words: "Fix issue 42".into(), files: Vec::new() });
    let (now, folder) = front(cx, &scene);
    assert_ne!(now, pane, "the Thread went on in the worktree");
    let folder = folder.expect("a folder");
    assert_eq!(folder.file_name().and_then(|name| name.to_str()), Some("issue-42-fix"), "{}", folder.display());
    assert!(git(&app, &["branch", "--list", "cursio/issue-42-fix"]).contains("cursio/issue-42-fix"), "the branch is named after it");
    let _ = std::fs::remove_dir_all(&dir);
}
