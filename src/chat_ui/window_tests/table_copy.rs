//! The copy sign of a table (`build215_thread_content_polish`, 4.2). A table in an answer could not be copied as a table: a selection of its cells gave their words
//! and the whole answer's copy gave the whole answer. One quiet sign stands under each table, at the right, and puts the table on the clipboard as Markdown. No
//! agent runs: the Thread is told by hand.

use super::message_time::{Boxes, at, boxes, live_thread_saying, middle, size_to};
use super::small_hands::press;
use super::*;
use gpui_kit::MouseButton;

const TABLE: &str = "A table:\n\n| name | size |\n| --- | ---: |\n| one | 1 |\n| two | 22 |\n\nAnd words after it.";

/// The signs that copy a table, by their names.
fn signs(found: &Boxes) -> Vec<(String, (f32, f32, f32, f32))> {
    found.iter().filter(|(name, _)| name.starts_with("chat-table-copy-")).map(|(name, place)| (name.clone(), *place)).collect()
}

fn clipboard_text(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

#[gpui_kit::test]
fn a_table_has_one_sign_under_it_at_the_right_and_it_copies_the_table_as_markdown(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, TABLE);
    let found = boxes(cx, handle);
    let drawn = signs(&found);
    assert_eq!(drawn.len(), 1, "one sign for one table: {:?}", found.keys().collect::<Vec<_>>());
    let (sign, answer) = (drawn[0].1, at(&found, "chat-said-1"));
    assert!(sign.0 + sign.2 <= answer.0 + answer.2 + 0.5 && sign.0 > answer.0 + answer.2 / 2.0, "in the right half of the answer, inside it: {sign:?} in {answer:?}");
    assert!(sign.1 > answer.1 + 60.0 && sign.1 + sign.3 < answer.1 + answer.3, "under the rows of the table and above the end of the answer: {sign:?} in {answer:?}");
    let (x, y) = middle(sign);
    press(cx, handle, x, y, MouseButton::Left, 1);
    cx.run_until_parked();
    let copied = clipboard_text(cx).expect("the table is on the clipboard");
    let lines: Vec<&str> = copied.lines().collect();
    assert_eq!(lines.len(), 4, "the header, the delimiter and two rows: {copied:?}");
    assert_eq!(lines[0], "| name | size |", "{copied:?}");
    assert!(lines[1].starts_with("| ") && lines[1].contains("--:"), "the delimiter keeps the alignment of the second column: {copied:?}");
    assert_eq!((lines[2], lines[3]), ("| one | 1 |", "| two | 22 |"), "{copied:?}");
}

#[gpui_kit::test]
fn two_tables_have_two_signs_and_what_is_no_table_has_none(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let two = "One:\n\n| a | b |\n| - | - |\n| 1 | 2 |\n\nTwo:\n\n| c | d |\n| - | - |\n| 3 | 4 |\n";
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, two);
    let found = boxes(cx, handle);
    let mut drawn = signs(&found);
    assert_eq!(drawn.len(), 2, "{:?}", found.keys().collect::<Vec<_>>());
    assert_ne!(drawn[0].0, drawn[1].0, "each has a name of its own");
    // A name ends in where its table begins in the words, so the names put the signs in the order of the tables (the boxes are kept in no order).
    drawn.sort_by_key(|(name, _)| name.rsplit('-').next().and_then(|at| at.parse::<usize>().ok()));
    assert!(drawn[0].1.1 < drawn[1].1.1, "the sign of the table that comes first is the higher: {drawn:?}");
}

#[gpui_kit::test]
fn a_fence_with_pipes_in_it_and_words_with_pipes_are_no_table_and_have_no_sign(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let words = "Code:\n\n```\n| a | b |\n| - | - |\n| 1 | 2 |\n```\n\nA line | with | pipes in it and no delimiter row under it.\n";
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, words);
    let found = boxes(cx, handle);
    assert!(signs(&found).is_empty(), "{:?}", signs(&found));
}

#[gpui_kit::test]
fn a_table_of_forty_columns_in_a_narrow_pane_has_one_sign_inside_the_answer_and_copies_every_column(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let header: String = (0..40).map(|at| format!("| col{at} ")).collect::<String>() + "|";
    let delimiter: String = (0..40).map(|_| "| --- ").collect::<String>() + "|";
    let row: String = (0..40).map(|at| format!("| a-long-cell-{at} ")).collect::<String>() + "|";
    let words = format!("Wide:\n\n{header}\n{delimiter}\n{row}\n{row}\n\nDone.");
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, &words);
    size_to(cx, handle, 320.0, 760.0);
    let found = boxes(cx, handle);
    let drawn = signs(&found);
    assert_eq!(drawn.len(), 1, "{:?}", found.keys().collect::<Vec<_>>());
    let (sign, answer) = (drawn[0].1, at(&found, "chat-said-1"));
    assert!(sign.0 >= answer.0 - 0.5 && sign.0 + sign.2 <= answer.0 + answer.2 + 0.5, "inside the answer, however wide the table: {sign:?} in {answer:?}");
    let (x, y) = middle(sign);
    press(cx, handle, x, y, MouseButton::Left, 1);
    cx.run_until_parked();
    let copied = clipboard_text(cx).expect("the table is on the clipboard");
    assert_eq!(copied.lines().count(), 4);
    assert_eq!(copied.lines().next().unwrap().matches(" | ").count(), 39, "forty columns, every one of them: {:.120}", copied);
}
