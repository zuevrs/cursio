//! `Open with TITLE` in the menu of a file chip (`viewer_lines`): a press hands the window the file that the menu was opened for and the viewer that was chosen. The words of the chip are not found again when it
//! is pressed: the folder where the agent works can change while the menu stands open, and the same words would then name another file than the one whose viewers were offered. No agent and no plugin runs: the
//! Thread is told by hand and the window's list of viewers is stood in for.

use super::mentions_and_drafts::a_project;
use super::message_time::{Boxes, at, boxes, middle, pass, said, size_to, tell, user};
use super::small_hands::press;
use super::*;
use gpui_kit::MouseButton;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

/// What the Thread asked the window to open with a viewer: the file, the plugin and the viewer, in the order it asked.
type Asked = Rc<RefCell<Vec<(PathBuf, String, String)>>>;

fn listening(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Asked {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let hearing = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::OpenFileWith { path, plugin, viewer } = event {
                hearing.borrow_mut().push((path.clone(), plugin.clone(), viewer.clone()));
            }
        })
        .detach()
    });
    asked
}

/// A Thread in a project of this run's own that said where `src/lib.rs` is, with one viewer offered for every file (what the window's list of plugins would give).
fn thread_with_a_viewer(cx: &mut TestAppContext, name: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, PathBuf, Asked) {
    let (guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = a_project(name);
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    view.update(cx, |view, _| {
        view.set_viewer_source(Rc::new(|_, _| vec![ViewerLine { plugin: "demo".into(), viewer: "table".into(), label: "Open with Table".into() }]));
    });
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, vec![user("where is it"), said("It is in `src/lib.rs`.")]);
    pass(cx, handle, &view, 1_000);
    let asked = listening(cx, &view);
    (guard, handle, terminal, view, dir, asked)
}

/// The menu of the chip `lib.rs`, opened with the right button as a hand opens it.
fn open_the_menu(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    let (x, y) = middle(at(&boxes(cx, handle), "chat-file-chip-lib.rs"));
    press(cx, handle, x, y, MouseButton::Right, 1);
    boxes(cx, handle)
}

#[gpui_kit::test]
fn a_chip_menu_offers_a_line_for_each_viewer_and_a_press_asks_the_window_for_the_chips_file_with_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view, dir, asked) = thread_with_a_viewer(cx, "open-with-line");
    let found = open_the_menu(cx, handle);
    let lines: Vec<&String> = found.keys().filter(|name| name.starts_with("chat-file-menu-")).collect();
    assert_eq!(lines, ["chat-file-menu-add", "chat-file-menu-copy", "chat-file-menu-open", "chat-file-menu-view-demo-table"], "the chip's own lines and the viewer's");
    let (x, y) = middle(at(&found, "chat-file-menu-view-demo-table"));
    press(cx, handle, x, y, MouseButton::Left, 1);
    assert_eq!(*asked.borrow(), [(dir.join("src").join("lib.rs"), "demo".to_string(), "table".to_string())], "the file of the chip and the viewer that was chosen, and nothing else is asked");
}

#[gpui_kit::test]
fn a_press_after_the_folder_of_the_agent_changed_asks_for_the_file_that_the_menu_was_opened_for_and_not_the_one_the_words_name_now(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, _view, dir, asked) = thread_with_a_viewer(cx, "open-with-folder");
    // Another project that has a `src/lib.rs` of its own, so that the same words name a file there too.
    let elsewhere = a_project("open-with-elsewhere");
    let found = open_the_menu(cx, handle);
    assert!(found.contains_key("chat-file-menu-view-demo-table"), "the menu offers the viewer: {:?}", found.keys().filter(|name| name.starts_with("chat-file-menu-")).collect::<Vec<_>>());
    // The agent goes to the other project while the menu stands open.
    terminal.update(cx, |terminal, _| terminal.cwd = Some(elsewhere.clone()));
    let (x, y) = middle(at(&found, "chat-file-menu-view-demo-table"));
    press(cx, handle, x, y, MouseButton::Left, 1);
    let asked = asked.borrow().clone();
    assert_eq!(asked.len(), 1, "one press, one asking: {asked:?}");
    assert_eq!(asked[0].0, dir.join("src").join("lib.rs"), "the file whose viewers were offered, and not {}", elsewhere.join("src").join("lib.rs").display());
}
