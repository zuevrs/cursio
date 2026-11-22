//! `Copy as cells` under a table (b3391), as the window has it: a second item beside the sign that copies the table as Markdown, and the press on it puts the cells on the clipboard,
//! a tab between them and a line for each row. (What the cells are is `tests/table_cells.rs`; the sign that copies the Markdown is `table_copy`.) No agent runs: the Thread is told by hand.

use super::message_time::{boxes, live_thread_saying, middle};
use super::small_hands::press;
use super::*;
use gpui_kit::MouseButton;

const TABLE: &str = "A table:\n\n| name | size |\n| --- | ---: |\n| one | 1 |\n| two | 22 |\n\nAnd words after it.";

#[gpui_kit::test]
fn a_table_has_a_second_item_that_copies_it_as_cells_beside_the_one_that_copies_the_markdown(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, TABLE);
    let found = boxes(cx, handle);
    let items: Vec<_> = found.iter().filter(|(name, _)| name.starts_with("chat-copy-cells-")).collect();
    assert_eq!(items.len(), 1, "one item for the one table: {:?}", found.keys().filter(|name| name.starts_with("chat-copy-")).collect::<Vec<_>>());
    let sign = found.iter().find(|(name, _)| name.starts_with("chat-copy-table-")).map(|(_, place)| *place).expect("the sign that copies the Markdown is still there");
    let cells = *items[0].1;
    assert!(cells.0 + cells.2 <= sign.0 + 0.5 && (cells.1 + cells.3 / 2.0 - (sign.1 + sign.3 / 2.0)).abs() < 12.0, "beside the sign, before it, in its line: {cells:?} {sign:?}");
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string())));
    let (x, y) = middle(cells);
    press(cx, handle, x, y, MouseButton::Left, 1);
    cx.run_until_parked();
    let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).expect("the cells are on the clipboard");
    assert_eq!(copied, "name\tsize\none\t1\ntwo\t22", "the header and the rows, a tab between the cells");
}
