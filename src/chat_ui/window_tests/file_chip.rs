//! A file that an answer names in code is a chip (b3265): the picture of the file, its name and the lines, a press on it shows the file in the window, and code that names no file of the Thread's folder stays
//! code. No agent runs: the Thread is told by hand.

use super::mentions_and_drafts::a_project;
use super::message_time::{boxes, middle, pass, said, size_to, tell, user};
use super::small_hands::press;
use super::*;
use gpui_kit::MouseButton;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

/// The files that the Thread asked the window to show, each with the line it named.
type Opened = Rc<RefCell<Vec<(PathBuf, Option<usize>)>>>;

/// What the Thread asked the window to show, in the order it asked, and the line each time (none for a file asked for as it opens).
fn opening(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Opened {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let listening = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| match event {
            ChatEvent::OpenFile(path) => listening.borrow_mut().push((path.clone(), None)),
            ChatEvent::OpenFileAt(path, line) => listening.borrow_mut().push((path.clone(), Some(*line))),
            _ => {}
        })
        .detach()
    });
    asked
}

#[gpui_kit::test]
fn code_that_names_a_file_of_the_folder_is_a_chip_that_shows_the_file_and_other_code_stays_code(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = a_project("file-chip");
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, vec![user("where is it"), said("It is in `src/lib.rs:2-3` and `README.md`, not in `missing.rs`, and `self.value` is a field.")]);
    pass(cx, handle, &view, 1_000);
    let found = boxes(cx, handle);
    let chips: Vec<&String> = found.keys().filter(|name| name.starts_with("chat-file-chip-")).collect();
    assert_eq!(chips, ["chat-file-chip-README.md", "chat-file-chip-lib.rs"], "the two files that are there are chips, and the code that names none is code: {:?}", found.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
    let opened = opening(cx, &view);
    let (x, y) = middle(found["chat-file-chip-lib.rs"]);
    press(cx, handle, x, y, MouseButton::Left, 1);
    // MENDED to the NEW fact: a chip of `src/lib.rs:2-3` shows the file at its first line (it showed it from the top, the lines being kept for the label only).
    assert_eq!(*opened.borrow(), [(dir.join("src/lib.rs"), Some(2))], "a press on the chip shows the file at the line the chip names");
}

#[gpui_kit::test]
fn a_thread_that_has_no_folder_has_no_file_chip(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    terminal.update(cx, |terminal, _| terminal.cwd = None);
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, vec![user("where is it"), said("It is in `src/lib.rs` and `README.md`.")]);
    pass(cx, handle, &view, 1_000);
    let found = boxes(cx, handle);
    assert!(!found.keys().any(|name| name.starts_with("chat-file-chip-")), "no folder, no file to be there: {:?}", found.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
}
