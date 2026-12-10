//! Words of a Thread that name a file with a line (`ChatEvent::OpenFileAt`, from a chip of `src/main.rs:12` or a link to `src/main.rs#L12`) read that file in the panel, on its Files tab, with
//! that line picked; a file named with no line (`ChatEvent::OpenFile`) is read as it opens, with none picked. The panes are stand-ins and pane 1 is a Thread, as in the table of the ways in.

use super::*;

/// The window of one project with pane 1 a Thread, the Thread's view, and the project's file `a.rs` of sixty lines.
fn a_thread(cx: &mut TestAppContext, name: &str) -> (Project, Opened, Entity<crate::chat_ui::ChatView>, PathBuf) {
    let project = project(name);
    let file = project.root.join("a.rs");
    let opened = open(cx, &project.root, 1280.0, &[1], &[1]);
    let chat = opened.2.read_with(cx, |ws, _| ws.panes[&1].chat.as_ref().expect("pane 1 is a Thread").clone());
    (project, opened, chat, file)
}

#[gpui_kit::test]
fn a_file_that_a_thread_named_with_a_line_is_read_in_the_panel_with_that_line_picked(cx: &mut TestAppContext) {
    let (_project, opened, chat, file) = a_thread(cx, "in-panel-thread-line");
    cx.update(|cx| chat.update(cx, |_, cx| cx.emit(crate::chat_ui::ChatEvent::OpenFileAt(file.clone(), 3))));
    settle(cx, opened.1);
    let (panel, subject) = opened.2.read_with(cx, |ws, _| (ws.files.open && ws.files.card.view == View::Files, ws.preview_subject()));
    assert!(panel, "the panel is open on its Files tab");
    assert_eq!(subject, Some((file, 3)), "the file is the one that was named, and the line that was named is the one picked");
}

#[gpui_kit::test]
fn a_file_that_a_thread_named_with_no_line_is_read_with_none_picked(cx: &mut TestAppContext) {
    let (_project, opened, chat, file) = a_thread(cx, "in-panel-thread-no-line");
    cx.update(|cx| chat.update(cx, |_, cx| cx.emit(crate::chat_ui::ChatEvent::OpenFile(file.clone()))));
    settle(cx, opened.1);
    let (subject, picked) = opened.2.read_with(cx, |ws, _| (ws.preview_subject(), ws.files.card.preview.as_ref().is_some_and(|preview| preview.picked.is_some())));
    assert_eq!(subject.map(|(path, _)| path), Some(file), "the file is shown");
    assert!(!picked, "no line was named, so none is picked");
}
