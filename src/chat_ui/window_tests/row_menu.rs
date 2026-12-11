//! The menu of a call's row, where the right button is let go on it (b3271, b3272): a command has `Open in Terminal Pane`, `Copy Command` and, where it printed words, `Copy output`, a call of a tool of a server has `Copy output` and
//! `Hide input` or `Show input`, a row of another kind has no menu of its own. What the lines are for each call is in the tests of `row_menu`. No agent runs: the Thread is told by hand.

use super::message_time::{at, boxes, middle, pass, size_to, tell, user};
use super::small_hands::press;
use super::*;
use crate::chat::Detail;
use gpui_kit::MouseButton;

/// A Thread that was told one call: `kind`, with the title and the words it was given, and what it printed.
fn thread_with_call(cx: &mut TestAppContext, kind: &str, title: &str, args: Option<&str>, printed: &[&str]) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    let told = vec![
        user("look into it"),
        Event::ToolBegan { id: "c1".into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: args.map(str::to_string) },
        Event::ToolEnded { id: "c1".into(), title: title.into(), ok: true, details: printed.iter().map(|line| Detail::Output((*line).to_string())).collect(), stopped: false },
    ];
    tell(cx, handle, &terminal, &view, told);
    pass(cx, handle, &view, 1_000);
    (guard, handle, view)
}

/// The right button let go on the header of the row `ix`; the names of the lines of the menu that opened, in the order they stand in.
fn menu_of_row(cx: &mut TestAppContext, handle: AnyWindowHandle, ix: usize) -> Vec<String> {
    let (x, y) = middle(at(&boxes(cx, handle), &format!("chat-tool-{ix}")));
    press(cx, handle, x, y, MouseButton::Right, 1);
    lines_of_menu(cx, handle)
}

fn lines_of_menu(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    let found = boxes(cx, handle);
    let mut lines: Vec<(f32, String)> = found.iter().filter(|(name, _)| name.starts_with("chat-row-menu-")).map(|(name, place)| (place.1, name.clone())).collect();
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines.into_iter().map(|(_, name)| name).collect()
}

fn pick(cx: &mut TestAppContext, handle: AnyWindowHandle, line: &str) {
    let (x, y) = middle(at(&boxes(cx, handle), line));
    press(cx, handle, x, y, MouseButton::Left, 1);
}

fn clipboard_text(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

/// What the Thread asked the window to type, in the order it asked.
fn typing(cx: &mut TestAppContext, view: &Entity<ChatView>) -> std::rc::Rc<std::cell::RefCell<Vec<String>>> {
    let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let listening = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::RunInTerminal(typed) = event {
                listening.borrow_mut().push(typed.clone());
            }
        })
        .detach()
    });
    asked
}

#[gpui_kit::test]
fn a_command_row_has_open_in_terminal_pane_and_copy_command_and_each_does_what_it_says(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = thread_with_call(cx, "execute", "cargo test --lib", None, &["test result: ok"]);
    let typed = typing(cx, &view);
    // Mended to the new fact: the command printed words, so a third line copies them (`a_command_row_copies_what_it_printed_as_its_box_prints_it`).
    assert_eq!(menu_of_row(cx, handle, 1), ["chat-row-menu-terminal", "chat-row-menu-command", "chat-row-menu-output"], "the lines about the command, the Terminal first, and then what it printed");
    pick(cx, handle, "chat-row-menu-command");
    assert_eq!(clipboard_text(cx).as_deref(), Some("cargo test --lib"), "the command is on the clipboard");
    assert!(lines_of_menu(cx, handle).is_empty(), "a pick puts the menu away");
    menu_of_row(cx, handle, 1);
    pick(cx, handle, "chat-row-menu-terminal");
    assert_eq!(*typed.borrow(), ["cargo test --lib"], "the Terminal tab is asked for with the command and no Return: it is not run");
}

#[gpui_kit::test]
fn a_command_row_copies_what_it_printed_as_its_box_prints_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _view) = thread_with_call(cx, "execute", "git status --short", None, &[" M src/a.rs", "?? notes.txt"]);
    menu_of_row(cx, handle, 1);
    pick(cx, handle, "chat-row-menu-output");
    assert_eq!(clipboard_text(cx).as_deref(), Some(" M src/a.rs\n?? notes.txt"), "the lines it printed, the way in of the first one with them");
    assert!(lines_of_menu(cx, handle).is_empty(), "a pick puts the menu away");
}

#[gpui_kit::test]
fn a_command_that_printed_nothing_has_no_line_for_its_output(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _view) = thread_with_call(cx, "execute", "touch a.txt", None, &[]);
    assert_eq!(menu_of_row(cx, handle, 1), ["chat-row-menu-terminal", "chat-row-menu-command"], "nothing to copy of what it printed");
}

#[gpui_kit::test]
fn a_command_of_more_lines_than_one_is_only_copied(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _view) = thread_with_call(cx, "execute", "echo one\necho two", None, &[]);
    assert_eq!(menu_of_row(cx, handle, 1), ["chat-row-menu-command"], "a Return between its lines would run the first before the rest is read");
    pick(cx, handle, "chat-row-menu-command");
    assert_eq!(clipboard_text(cx).as_deref(), Some("echo one\necho two"), "the whole command");
}

#[gpui_kit::test]
fn a_call_of_a_tool_of_a_server_copies_its_output_and_takes_its_input_off_the_row_and_puts_it_back(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _view) = thread_with_call(cx, "other", "Tool: docs/search", Some("query layout"), &["three results"]);
    assert!(boxes(cx, handle).contains_key("chat-line-args-1"), "the row says what the call was given");
    assert_eq!(menu_of_row(cx, handle, 1), ["chat-row-menu-output", "chat-row-menu-hide"]);
    pick(cx, handle, "chat-row-menu-output");
    assert_eq!(clipboard_text(cx).as_deref(), Some("three results"), "what the call printed is on the clipboard");
    menu_of_row(cx, handle, 1);
    pick(cx, handle, "chat-row-menu-hide");
    assert!(!boxes(cx, handle).contains_key("chat-line-args-1"), "the words of what it was given are off the row");
    assert_eq!(menu_of_row(cx, handle, 1), ["chat-row-menu-output", "chat-row-menu-show"], "and the menu offers to put them back");
    pick(cx, handle, "chat-row-menu-show");
    assert!(boxes(cx, handle).contains_key("chat-line-args-1"), "they are on the row again");
}

#[gpui_kit::test]
fn a_row_of_another_kind_has_no_menu_of_its_own(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _view) = thread_with_call(cx, "read", "Read src/lib.rs", None, &["fn main() {}"]);
    assert!(menu_of_row(cx, handle, 1).is_empty(), "no line of the row's menu is drawn");
}
