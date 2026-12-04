//! The two rows of the settings about how the lines of a Thread are set (`thread_width`, `wrap_code`), as a Thread that is open takes them up with no restart: the messages and the
//! field are as wide as the step says in a pane that is wider (`Wide` has no cap), a pane that is narrower than any of them has all of itself, and the long lines of a block of code, of
//! a diff wrap to the next line where the settings say so and go on past the edge where they do not; what a command printed always wraps. No agent runs.

use super::edit_and_revert::{Boxes, drawn_at};
use super::menus_and_slash::names_with;
use super::well_rule;
use super::*;
use crate::chat::{Detail, How};
use crate::config::ThreadWidth;

type Box4 = (f32, f32, f32, f32);

/// An answer that is one block of code of `lines` lines, one of which is `long` letters wide, as a person's question and its answer.
fn code_thread(lines: usize, long: usize) -> Vec<Event> {
    let body: String = (0..lines).map(|at| if at == 1 { format!("let long = \"{}\";\n", "x".repeat(long)) } else { format!("let short_{at} = {at};\n") }).collect();
    vec![
        Event::User { text: "show it".into(), queued: false, files: Vec::new() },
        Event::Said { text: format!("Here it is:\n\n```rust\n{body}```\n"), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]
}

/// The Thread takes the two choices, as one that is open does when the settings change.
fn choose(cx: &mut TestAppContext, view: &Entity<ChatView>, width: ThreadWidth, wrap: bool) {
    cx.update(|cx| view.update(cx, |view, cx| view.set_column_look(width, wrap, cx)));
}

/// A box that is drawn, by its name.
fn box_of(boxes: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", names_with(boxes, "chat-")))
}

/// The window `width` points wide, drawn until it settles.
fn at(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_at(window, cx, width)).unwrap()
}

/// The block of code that is drawn and the box of its lines.
fn block_and_lines(boxes: &Boxes) -> (Box4, Box4) {
    let lines = names_with(boxes, "chat-block-lines-");
    assert_eq!(lines.len(), 1, "one block of code: {:?}", names_with(boxes, "chat-"));
    let id = lines[0].trim_start_matches("chat-block-lines-").to_string();
    (box_of(boxes, &format!("chat-code-{id}")), boxes[&lines[0]])
}

#[gpui_kit::test]
fn the_messages_and_the_field_are_as_wide_as_the_step_that_is_chosen_and_an_open_thread_takes_each_step_up(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, code_thread(3, 20));
    // Nothing chosen: the column that it has always been.
    let boxes = at(cx, handle, 1400.0);
    assert!((box_of(&boxes, "msg-box-0").2 - COLUMN).abs() < 1.0, "a message is the column wide: {:?}", box_of(&boxes, "msg-box-0"));
    assert!((box_of(&boxes, "chat-field").2 - COLUMN).abs() <= 2.0, "and so is the field: {:?}", box_of(&boxes, "chat-field"));
    // Narrow: a column of 640, in the middle of what is left.
    choose(cx, &view, ThreadWidth::Narrow, false);
    let boxes = at(cx, handle, 1400.0);
    assert!((box_of(&boxes, "msg-box-0").2 - 640.0).abs() < 1.0, "narrow: a message is 640 wide: {:?}", box_of(&boxes, "msg-box-0"));
    assert!((box_of(&boxes, "chat-field").2 - 640.0).abs() <= 2.0, "narrow: the field is too: {:?}", box_of(&boxes, "chat-field"));
    // Wide: no cap, the pane's own width less the margins at each side.
    choose(cx, &view, ThreadWidth::Wide, false);
    let boxes = at(cx, handle, 1400.0);
    let (message, field) = (box_of(&boxes, "msg-box-0"), box_of(&boxes, "chat-field"));
    assert!(message.2 > 1200.0 && message.2 <= 1400.0, "wide: a message has the pane: {message:?}");
    assert!(field.2 > 1200.0 && field.2 <= 1400.0, "wide: so has the field: {field:?}");
    // Back to the one that it was: the column is 780 again, with no restart.
    choose(cx, &view, ThreadWidth::Normal, false);
    let boxes = at(cx, handle, 1400.0);
    assert!((box_of(&boxes, "msg-box-0").2 - COLUMN).abs() < 1.0 && (box_of(&boxes, "chat-field").2 - COLUMN).abs() <= 2.0, "normal again: {:?}", box_of(&boxes, "msg-box-0"));
}

#[gpui_kit::test]
fn a_pane_that_is_narrower_than_the_column_has_all_of_itself_whichever_step_is_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, code_thread(3, 20));
    // Mended to the new fact (his A1083a, b4001; rule 8): the one message of this Thread keeps the strip's room at its left, which the words take one frame after the pane is measured, so the pane is
    // measured once before the first step is read (it was read a frame early, with no room kept, and the two after it with it: 468 and then 444 twice).
    at(cx, handle, 500.0);
    let mut seen = Vec::new();
    for step in [ThreadWidth::Narrow, ThreadWidth::Normal, ThreadWidth::Wide] {
        choose(cx, &view, step, false);
        let boxes = at(cx, handle, 500.0);
        seen.push((box_of(&boxes, "msg-box-0").2, box_of(&boxes, "chat-field").2));
    }
    assert!(seen.iter().all(|(message, field)| (message - seen[0].0).abs() < 1.0 && (field - seen[0].1).abs() < 1.0), "the same width at each step: {seen:?}");
    assert!(seen[0].0 > 440.0, "and nearly all of the pane: {seen:?}");
}

#[gpui_kit::test]
fn the_choice_of_a_step_does_not_wrap_anything_and_the_wrap_does_not_change_the_width(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, code_thread(6, 400));
    choose(cx, &view, ThreadWidth::Wide, false);
    let (block, lines) = block_and_lines(&at(cx, handle, 1000.0));
    assert!(lines.2 > block.2 + 100.0, "wide leaves the long line to scroll along: {lines:?} in {block:?}");
    choose(cx, &view, ThreadWidth::Normal, true);
    let boxes = at(cx, handle, 1400.0);
    assert!((box_of(&boxes, "msg-box-0").2 - COLUMN).abs() < 1.0, "the wrap leaves the column as it was: {:?}", box_of(&boxes, "msg-box-0"));
}

#[gpui_kit::test]
fn the_long_lines_of_a_block_of_code_wrap_where_the_settings_say_so_and_scroll_along_where_they_do_not(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, code_thread(6, 400));
    // Nothing chosen: the long line goes on past the edge of the block, as it always did.
    let (block, lines) = block_and_lines(&at(cx, handle, 860.0));
    assert!(lines.2 > block.2 + 100.0, "the line is wider than the block: lines {lines:?}, block {block:?}");
    let one_row_each = lines.3;
    // Wrap: the lines are as wide as the block and the long one is set over more rows, so the block is taller.
    choose(cx, &view, ThreadWidth::Normal, true);
    let (block, lines) = block_and_lines(&at(cx, handle, 860.0));
    assert!(lines.2 <= block.2 + 0.5, "nothing goes on past the edge: lines {lines:?}, block {block:?}");
    assert!(lines.3 > one_row_each + 40.0, "the long line takes rows of its own: {} high, was {one_row_each}", lines.3);
    // And back: the line scrolls along again and the block is as tall as it was.
    choose(cx, &view, ThreadWidth::Normal, false);
    let (block, lines) = block_and_lines(&at(cx, handle, 860.0));
    assert!(lines.2 > block.2 + 100.0 && (lines.3 - one_row_each).abs() < 1.0, "as it was: lines {lines:?}, block {block:?}, {one_row_each} high");
}

#[gpui_kit::test]
fn a_block_of_code_whose_lines_all_fit_is_the_same_with_the_wrap_on_or_off(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, code_thread(4, 10));
    let (block_off, lines_off) = block_and_lines(&at(cx, handle, 860.0));
    choose(cx, &view, ThreadWidth::Normal, true);
    let (block_on, lines_on) = block_and_lines(&at(cx, handle, 860.0));
    assert!((block_on.2 - block_off.2).abs() < 1.0 && (block_on.3 - block_off.3).abs() < 1.0, "the block is the same: {block_off:?} and {block_on:?}");
    assert!((lines_on.3 - lines_off.3).abs() < 1.0, "and so are its lines: {lines_off:?} and {lines_on:?}");
}

#[gpui_kit::test]
fn the_long_line_a_command_printed_wraps_whatever_the_settings_say(cx: &mut TestAppContext) {
    // Mended to the new fact (b4723): what a command printed is never cut at its end, and the setting is not asked; it was cut where the setting said no.
    let long = format!("compiling {}", "x".repeat(600));
    let (_guard, handle, view) = well_rule::opened(cx, vec![Detail::Output(long)]);
    let off = well_rule::drawn_at(cx, handle, &view, 860.0)[&format!("chat-tool-out-{}", well_rule::CALL)];
    assert!(off.3 > 2.0 * well::line(), "the line is set over rows of its own with the wrap off: {} high", off.3);
    choose(cx, &view, ThreadWidth::Normal, true);
    let on = well_rule::drawn_at(cx, handle, &view, 860.0)[&format!("chat-tool-out-{}", well_rule::CALL)];
    assert!((on.3 - off.3).abs() < 1.0, "and the same with it on: {} high, was {}", on.3, off.3);
}

#[gpui_kit::test]
fn the_long_lines_of_a_change_in_the_box_of_a_command_wrap_as_the_lines_it_printed_do(cx: &mut TestAppContext) {
    // Mended to the new fact (b4723): the box of a command wraps every line it holds, the lines of a change too, and the setting is not asked; they were cut where the setting said no.
    let (old, new) = (format!("let old = \"{}\";", "a".repeat(500)), format!("let new = \"{}\";", "b".repeat(500)));
    let (_guard, handle, view) = well_rule::opened(cx, vec![Detail::File("src/parse.rs".into()), Detail::Removed(old), Detail::Added(new)]);
    let off = well_rule::drawn_at(cx, handle, &view, 860.0)[&format!("chat-tool-out-{}", well_rule::CALL)];
    assert!(off.3 > 4.0 * well::line(), "the two lines of the change are set over rows of their own with the wrap off: {} high", off.3);
    choose(cx, &view, ThreadWidth::Normal, true);
    let on = well_rule::drawn_at(cx, handle, &view, 860.0)[&format!("chat-tool-out-{}", well_rule::CALL)];
    assert!((on.3 - off.3).abs() < 1.0, "and the same with it on: {} high, was {}", on.3, off.3);
}

#[gpui_kit::test]
fn a_thread_that_is_made_starts_from_the_config_and_not_from_what_another_thread_of_the_window_chose(cx: &mut TestAppContext) {
    // Two windows, one after the other: each is its own block, so that the lock of the first is let go before the second asks for it.
    {
        let (_guard, _handle, _terminal, view) = chat_window(cx, true, code_thread(3, 20));
        choose(cx, &view, ThreadWidth::Wide, true);
        assert_eq!(cx.update(|cx| view.read(cx).column_look), (ThreadWidth::Wide, true), "the Thread says what it was told");
    }
    let (_guard, handle, _terminal, view) = chat_window(cx, true, code_thread(3, 20));
    assert_eq!(cx.update(|cx| view.read(cx).column_look), (ThreadWidth::Normal, false), "a test's config says nothing");
    let boxes = at(cx, handle, 1400.0);
    assert!((box_of(&boxes, "msg-box-0").2 - COLUMN).abs() < 1.0, "the new Thread is the column that the config says: {:?}", box_of(&boxes, "msg-box-0"));
}
