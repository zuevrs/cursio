//! The Thread's type, at Cursor's own numbers (`build14_thread_type`: the owner found the Thread's type and room smaller than Cursor's, and chose
//! the classic ones). What is pinned here is how the numbers hang together, so that one of them cannot move alone: the prose and its line, the
//! field that is set on the same line, the room between blocks, what a row and a block of code share, and the headings over the prose. What the
//! window draws of them is in `window_tests/`, which reads these consts and does not paste their numbers.

use super::*;

#[test]
fn the_prose_is_14_on_a_line_of_22_and_the_field_is_set_on_the_same_line() {
    assert_eq!((PROSE, PROSE_LINE), (14.0, 1.6), "Cursor's `--cursor-font-size-lg` and its line of 1.6");
    // GPUI draws an explicit line at a whole number of points: 22.4 is 22, and what needs a whole number reads the drawn one.
    assert_eq!(PROSE_LINE_DRAWN, 22.0);
    assert_eq!(field::LINE, PROSE_LINE_DRAWN, "what is typed stands on the line of what is read");
    assert_eq!(field::LINE.fract(), 0.0, "the card of the field stands on whole points");
}

#[test]
fn a_block_of_what_is_said_is_a_block_gap_from_the_next_whoever_sets_the_room() {
    assert_eq!(BLOCK_GAP, 16.0, "Cursor's `--conversation-block-gap`");
    // The library sets the room between the blocks it sets itself, and Cursio sets it between the rows an answer is cut into: one number.
    let style = code_blocks::prose_style(Theme::new(Appearance::Dark));
    assert_eq!(style.paragraph_gap, gpui_kit::rems(BLOCK_GAP / 16.0), "the library's gap is the block gap");
    // A list that Cursio draws itself keeps its items a step of the S scale apart, and no further than a block is from the next.
    const { assert!(LIST_GAP >= S1 && LIST_GAP < BLOCK_GAP, "a list is tighter than the blocks round it") };
}

#[test]
fn code_and_the_title_of_a_row_are_one_size_and_the_small_print_is_under_them() {
    // A line that has a verb and a path in the mono font has one baseline only if the two are one size.
    assert_eq!(CODE, THREAD_ROW);
    const { assert!(THREAD_META < THREAD_ROW && THREAD_ROW < PROSE, "small print, the row, the prose: each a step over the one before") };
    // What is not the Thread's alone was not moved: the new Thread's room, the menus, the chips and the strips docked on the field read these.
    const { assert!(META <= THREAD_META && ROW <= THREAD_ROW, "the Thread's own sizes are never under the shared ones") };
    assert_eq!((ROW, META), (12.0, 11.0), "the shared sizes are what they were");
}

#[test]
fn the_row_of_a_tool_keeps_its_24_point_box_whatever_the_size_of_its_words() {
    // The words are 13 (`THREAD_ROW`) and their own line would be 21; the row is given the line that makes its box the 24 of a control.
    assert_eq!(rich::TOOL_LINE + 4.0, crate::controls::HIT);
    const { assert!(THREAD_ROW <= rich::TOOL_LINE, "the words fit the line they are set on") };
}

#[test]
fn the_headings_step_down_to_the_size_of_the_prose() {
    let sizes: Vec<f32> = (1..=6).map(code_blocks::heading_size).collect();
    assert_eq!(sizes[..3], [22.0, 18.0, 16.0], "Cursor classic's three heading steps");
    assert!(sizes.windows(2).all(|pair| pair[0] >= pair[1]), "a lower heading is never bigger: {sizes:?}");
    assert_eq!(sizes[3], PROSE, "the fourth level and the rest are the size of the words they stand over");
    assert!(sizes[2] > PROSE, "even the third is a step over the prose");
}
