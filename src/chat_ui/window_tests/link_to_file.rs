//! A link in the words whose destination is a path of the Thread's folder (`[the library](src/lib.rs#L2-L3)`) shows that file in the window, as the chip of the same path does, at the first line
//! the destination named when it named one, and a link to a file that is not there does nothing. No agent runs: the Thread is told by hand.

use super::mentions_and_drafts::a_project;
use super::message_time::{at, boxes, live_thread_saying};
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

/// The words of the Thread's answer are all one link; this is a place on them.
fn on_the_link(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (f32, f32) {
    let answer = at(&boxes(cx, handle), "chat-said-1");
    (answer.0 + 40.0, answer.1 + 12.0)
}

#[gpui_kit::test]
fn a_link_to_a_file_of_the_folder_shows_the_file_at_its_first_line_and_nothing_goes_to_the_system(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = live_thread_saying(cx, "[Read the whole library file of the project here](src/lib.rs#L2-L3)");
    let dir = a_project("link-to-file");
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    let opened = opening(cx, &view);
    let (x, y) = on_the_link(cx, handle);
    press(cx, handle, x, y, MouseButton::Left, 1);
    assert_eq!(*opened.borrow(), [(dir.join("src/lib.rs"), Some(2))], "a press on a link to a file shows the file at the line the link named");
    assert_eq!(cx.opened_url(), None, "and nothing is handed to the system");
}

#[gpui_kit::test]
fn a_link_to_a_file_that_names_no_line_shows_the_file_as_it_opens(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = live_thread_saying(cx, "[Read the whole library file of the project here](src/lib.rs)");
    let dir = a_project("link-to-file-plain");
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    let opened = opening(cx, &view);
    let (x, y) = on_the_link(cx, handle);
    press(cx, handle, x, y, MouseButton::Left, 1);
    assert_eq!(*opened.borrow(), [(dir.join("src/lib.rs"), None)], "no line was named, so none is asked for");
    assert_eq!(cx.opened_url(), None);
}

#[gpui_kit::test]
fn a_link_to_a_file_that_is_not_there_does_nothing(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = live_thread_saying(cx, "[Read the whole missing file of the project here](src/missing.rs#L2)");
    let dir = a_project("link-to-nothing");
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    let opened = opening(cx, &view);
    let (x, y) = on_the_link(cx, handle);
    press(cx, handle, x, y, MouseButton::Left, 1);
    assert!(opened.borrow().is_empty(), "a file that is not there is not shown: {:?}", opened.borrow());
    assert_eq!(cx.opened_url(), None);
}
