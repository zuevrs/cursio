//! `Expand` under a table of an answer (b3264): a press on it puts a copy of the table in a sheet over the Thread, with the table's own two copies and no second `Expand`, and
//! `Close` or Escape puts the sheet away. No agent runs: the Thread is told by hand.

use super::message_time::{boxes, live_thread_saying, middle};
use super::small_hands::press;
use super::*;
use gpui_kit::MouseButton;

const TABLE: &str = "A table:\n\n| name | size |\n| --- | ---: |\n| one | 1 |\n| two | 22 |\n\nAnd words after it.";

fn named_like(found: &super::message_time::Boxes, prefix: &str) -> Vec<String> {
    found.keys().filter(|name| name.starts_with(prefix)).cloned().collect()
}

fn field_has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read_with(cx, |view, _| view.focus.is_focused(window))).unwrap()
}

#[gpui_kit::test]
fn expand_under_a_table_puts_a_copy_of_it_in_a_sheet_over_the_thread_and_close_and_escape_put_the_sheet_away(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = live_thread_saying(cx, TABLE);
    let found = boxes(cx, handle);
    let expand = named_like(&found, "chat-table-expand-");
    assert_eq!(expand.len(), 1, "one Expand for the one table: {:?}", named_like(&found, "chat-"));
    assert!(named_like(&found, "chat-table-big").is_empty(), "no sheet before it is asked for");
    assert_eq!(named_like(&found, "chat-copy-cells-").len(), 1, "one copy of the table");

    let (x, y) = middle(found[&expand[0]]);
    press(cx, handle, x, y, MouseButton::Left, 1);
    cx.run_until_parked();
    let open = boxes(cx, handle);
    assert!(open.contains_key("chat-table-big"), "the sheet is there: {:?}", named_like(&open, "chat-"));
    assert!(open.contains_key("chat-table-big-close") && open.contains_key("chat-table-big-body"), "the way to close it and the room that holds the table: {:?}", named_like(&open, "chat-table-big"));
    assert_eq!(named_like(&open, "chat-copy-cells-").len(), 2, "the table of the sheet has its own copies, beside the one of the row: {:?}", named_like(&open, "chat-copy-"));
    assert_eq!(named_like(&open, "chat-table-expand-").len(), 1, "and no `Expand` of its own");

    let (x, y) = middle(open["chat-table-big-close"]);
    press(cx, handle, x, y, MouseButton::Left, 1);
    cx.run_until_parked();
    assert!(named_like(&boxes(cx, handle), "chat-table-big").is_empty(), "Close puts the sheet away");

    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.focus, cx))).unwrap();
    let (x, y) = middle(boxes(cx, handle)[&expand[0]]);
    press(cx, handle, x, y, MouseButton::Left, 1);
    cx.run_until_parked();
    assert!(boxes(cx, handle).contains_key("chat-table-big"), "it opens again");
    assert!(!field_has_the_keyboard(cx, handle, &view), "the sheet has the keyboard while it is up, wherever it was");
    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
    assert!(named_like(&boxes(cx, handle), "chat-table-big").is_empty(), "Escape puts the sheet away");
    assert!(field_has_the_keyboard(cx, handle, &view), "and the field has the keyboard back");
}
