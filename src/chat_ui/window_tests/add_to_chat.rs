//! `Add to the Thread` (Cursor's `Add to Chat`) in the menu of a link to a file and in the menu of a file chip (b3267): the file goes along with the next message, as a chip in the field, as a file that is dropped on it does. The door of a
//! page (`@url`, which reads the page with a program of the system) is the same line for a web address, and is not run here: a test reads no page. No agent runs: the Thread is told by hand.

use super::mentions_and_drafts::a_project;
use super::message_time::{at, boxes, middle, pass, said, size_to, tell, user};
use super::small_hands::press;
use super::*;
use gpui_kit::MouseButton;

/// A Thread whose folder is a project of this run's own, and that said `answer`.
fn thread_saying(cx: &mut TestAppContext, name: &str, answer: impl Fn(&std::path::Path) -> String) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>, std::path::PathBuf) {
    let (guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = a_project(name);
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, vec![user("where is it"), said(&answer(&dir))]);
    pass(cx, handle, &view, 1_000);
    (guard, handle, view, dir)
}

#[gpui_kit::test]
fn a_link_to_a_file_has_add_to_chat_in_its_menu_and_the_file_goes_along_with_the_next_message(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view, dir) = thread_saying(cx, "add-to-chat-link", |dir| format!("[Read the readme of the project here]({})", crate::testkit::file_address(&dir.join("README.md"))));
    let answer = at(&boxes(cx, handle), "chat-said-1");
    press(cx, handle, answer.0 + 40.0, answer.1 + 12.0, MouseButton::Right, 1);
    let found = boxes(cx, handle);
    assert!(found.contains_key("chat-link-menu-add"), "the menu of the link has the line: {:?}", found.keys().filter(|name| name.starts_with("chat-link-menu")).collect::<Vec<_>>());
    let (x, y) = middle(at(&found, "chat-link-menu-add"));
    press(cx, handle, x, y, MouseButton::Left, 1);
    assert_eq!(cx.update(|cx| view.read(cx).attached()), [dir.join("README.md").display().to_string()], "the file is a chip of the field, to go along with the next message");
}

#[gpui_kit::test]
fn a_file_chip_has_a_menu_that_opens_the_file_adds_it_to_the_chat_and_copies_its_path(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view, dir) = thread_saying(cx, "add-to-chat-chip", |_| "It is in `src/lib.rs`.".to_string());
    let chip = at(&boxes(cx, handle), "chat-file-chip-lib.rs");
    let (x, y) = middle(chip);
    press(cx, handle, x, y, MouseButton::Right, 1);
    let found = boxes(cx, handle);
    let lines: Vec<&String> = found.keys().filter(|name| name.starts_with("chat-file-menu-")).collect();
    assert_eq!(lines, ["chat-file-menu-add", "chat-file-menu-copy", "chat-file-menu-open"], "the chip's menu");
    let (x, y) = middle(at(&found, "chat-file-menu-add"));
    press(cx, handle, x, y, MouseButton::Left, 1);
    assert_eq!(cx.update(|cx| view.read(cx).attached()), [dir.join("src").join("lib.rs").display().to_string()], "the file goes along with the next message");
}
