//! The line that the first Task says under its field (`COPY_NOTE`) is counted as said when the Thread draws it (b1474). The window used to count it at the moment that it
//! decided the Thread was to say it (`isolation_looked`), and a pane that was too low for the line (`chat_ui::isolation::note_fits`) never drew it: nobody was told, and no Task
//! after the first was given the line either. The scene and its helpers are those of `tests.rs`.

use super::*;
use crate::workspace::popover_kit::drawn;
use gpui_kit::{px, size};

/// Whether the window keeps that the line was said, for the layout file.
fn told(cx: &mut TestAppContext, scene: &Scene) -> bool {
    cx.update(|cx| scene.2.read(cx).state(cx).task_worktree_told)
}

/// The window is made `width` x `height` and draws what is in it: the names of the line, if it is drawn.
fn drawn_at(cx: &mut TestAppContext, scene: &Scene, width: f32, height: f32) -> Vec<String> {
    cx.simulate_window_resize(scene.1, size(px(width), px(height)));
    cx.run_until_parked();
    let names = drawn(cx, scene.1, "chat-isolation-note");
    cx.run_until_parked();
    names
}

/// A Thread in pane `id` that a door opened for a Task: it wants a worktree, so it has a copy to make and the line to say.
fn a_task(cx: &mut TestAppContext, scene: &Scene, id: PaneId, folder: &Path) {
    cx.update(|cx| {
        scene.2.update(cx, |ws, _| {
            ws.isolation.panes.insert(id, Where { wanted: true, ..Where::new(folder.to_path_buf()) });
        })
    });
}

#[gpui_kit::test]
fn the_first_task_is_counted_as_having_said_its_line_when_the_thread_draws_it_and_not_when_the_window_decides_that_it_is_to(cx: &mut TestAppContext) {
    let dir = world("note-drawn");
    let app = repo(&dir.join("app"));
    let scene = scene(cx, 91, &app, &dir.join("tasks"));
    // The window is as low as a window can be made (320 x 150) before anything is drawn in it, so that the line has no room from its first frame.
    cx.simulate_window_resize(scene.1, size(px(320.0), px(150.0)));
    cx.run_until_parked();
    a_task(cx, &scene, 91, &app);
    ask(cx, &scene, 91, IsolationChoice::Look);
    let said = chip(cx, &scene, 91).expect("git looked at the folder, and it is a repository");
    assert!(said.note_stands(), "the window has decided that the first Task says its line: {said:?}");
    // The line has no room in a pane that low and is not drawn, so nobody has read it.
    assert!(drawn_at(cx, &scene, 320.0, 150.0).is_empty(), "a pane that low has no room for the line");
    assert!(!told(cx, &scene), "a line that was never drawn was not said: the next Task, or the next window, is still to say it");
    // The pane grows: the line is drawn at last, and that is when it is said.
    assert_eq!(drawn_at(cx, &scene, 900.0, 800.0), ["chat-isolation-note"], "a pane that has the room draws the line");
    assert!(told(cx, &scene), "and the window keeps that it was said, for the layout file");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two Threads that were told to say the line before either drew it (the window decided for both at one look of their folder) do not both say it: the first to draw it says
/// it, and the other one, which would have said it a second time, says nothing.
#[gpui_kit::test]
fn the_first_thread_that_draws_the_line_says_it_and_the_other_that_was_to_says_nothing(cx: &mut TestAppContext) {
    let dir = world("note-first");
    let app = repo(&dir.join("app"));
    let scene = scene(cx, 92, &app, &dir.join("tasks"));
    // Pane 92 is a real Thread: in a pane that has the room it would draw the line the moment that the look is over, and say it. The window is as low as it can be made, so that
    // neither draws it and the two are told to say it before either has.
    cx.simulate_window_resize(scene.1, size(px(320.0), px(150.0)));
    cx.run_until_parked();
    for id in [92, 93] {
        a_task(cx, &scene, id, &app);
    }
    ask(cx, &scene, 92, IsolationChoice::Look);
    for id in [92, 93] {
        assert!(chip(cx, &scene, id).is_some_and(|said| said.note_stands()), "the look of the folder decided for pane {id}");
    }
    assert!(!told(cx, &scene), "and nothing was drawn");
    ask(cx, &scene, 93, IsolationChoice::NoteDrawn);
    assert!(told(cx, &scene), "the Thread that drew the line said it");
    assert!(chip(cx, &scene, 93).is_some_and(|said| said.note_stands()), "its line stays while it is in its room");
    assert!(chip(cx, &scene, 92).is_some_and(|said| !said.note_stands()), "the other says nothing: the line is said once");
    // A second call of the other one (a frame that was already drawn when the first was told) changes nothing.
    ask(cx, &scene, 92, IsolationChoice::NoteDrawn);
    assert!(chip(cx, &scene, 92).is_some_and(|said| !said.note_stands()), "a line that is said is not said again");
    let _ = std::fs::remove_dir_all(&dir);
}
