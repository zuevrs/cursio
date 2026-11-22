//! The Thread's type, at the numbers of Cursor's glass window (`build14_thread_type` built its classic ones, 14 on 22; the owner chose the
//! glass ones on 2026-10-23 and `build15_thread_type_b` built them). What is pinned here is how the numbers hang together, so that one of them
//! cannot move alone: the prose and its line, the field that is set on the same line, the room between blocks, the sizes of a row, of code and of
//! the small print, the box of a row of a tool and the headings over the prose. What the window draws of them is in `window_tests/`, which reads these
//! consts and does not paste their numbers. Where each number of the table may stand in the drawing, a gap or an edge, is `thread_set.rs`, with the
//! reason of each, and the lints that read the states of `thread_scenes` at three widths against it are `window_tests/thread_gaps_lint.rs` and `thread_edges_lint.rs`: a
//! number that moves here moves the set, and a number that is new needs a row there.

use super::*;

#[test]
fn the_prose_is_15_on_a_line_of_24_and_the_field_is_set_on_the_same_line() {
    assert_eq!((PROSE, PROSE_LINE), (15.0, 1.6), "the text of Cursor's glass window and its line of 1.6");
    // GPUI draws an explicit line at a whole number of points: what needs a whole number reads the drawn one, which is 24 at these numbers.
    assert_eq!(PROSE_LINE_DRAWN, 24.0);
    assert_eq!(PROSE * PROSE_LINE, PROSE_LINE_DRAWN, "the line is a whole number of points already, so nothing is rounded off it");
    assert_eq!(field::LINE, PROSE_LINE_DRAWN, "what is typed stands on the line of what is read");
    assert_eq!(field::LINE.fract(), 0.0, "the card of the field stands on whole points");
}

#[test]
fn a_block_of_what_is_said_is_a_block_gap_from_the_next_except_at_a_heading_whoever_sets_the_room() {
    assert_eq!(BLOCK_GAP, 16.0, "Cursor's `--conversation-block-gap`, the same in its glass window as in its classic one");
    // The library sets the room between the blocks it sets itself, and Cursio sets it between the rows an answer is cut into: one number.
    let style = code_blocks::prose_style(Theme::new(Appearance::Dark));
    assert_eq!(style.paragraph_gap, gpui_kit::rems(BLOCK_GAP / 16.0), "the library's gap is the block gap");
    // A list that Cursio draws itself keeps its items a step of the S scale apart, and no further than a block is from the next.
    const { assert!(LIST_GAP >= S1 && LIST_GAP < BLOCK_GAP, "a list is tighter than the blocks round it") };
    // A heading is the pair that is not a block gap. The block under it is the first of its section and stands a step of the S scale under it (Cursor's
    // `heading-after`, 4; the library has no gap that a heading can carry, so `code_blocks::gap_between` sets it for the answer that is one row, for the rows of a long one and for a fold),
    // and it stands the room that it had over it before, the block gap and a step of its own, from what it follows.
    assert_eq!((HEADING_AFTER, HEADING_BEFORE), (S1, BLOCK_GAP + S2), "a step under a heading, a block gap and a step over it");
    const { assert!(HEADING_AFTER < BLOCK_GAP && BLOCK_GAP < HEADING_BEFORE, "a heading stands near what it heads and far from what it follows") };
    // The list under a paragraph is the other pair that is not a block gap. It stands a step of the S scale under the words that bring it in (Cursor's
    // `list-before`, 8), the room that its own items have between them, so that the two read as one; every other block over a list is a block gap from it.
    assert_eq!(LIST_BEFORE, S2, "a step under the paragraph that brings a list in");
    assert_eq!(LIST_BEFORE, LIST_GAP, "as far from the paragraph as the items are from each other");
    const { assert!(HEADING_AFTER < LIST_BEFORE && LIST_BEFORE < BLOCK_GAP, "a list stands nearer its paragraph than a block does from the next, and further than a heading from its section") };
}

#[test]
fn the_title_of_a_row_is_the_size_of_the_prose_and_code_a_point_under_it_and_the_small_print_is_under_both() {
    // MENDED to the new fact (the zone of the rows, S13-02): the title of a row was 14 and one size with code, so that a line that has a verb and a path in the mono font had
    // one baseline. Cursor sets a tool's row by the conversation's own size, which is the prose's 15, and its small print by the two sizes under it, 13 and 12. `CODE` stays 14: no
    // number of Cursor's is read for it here, and the blocks of code of an answer are set in it; the mono words of a row keep it, a point under their verb, and the line gives
    // every piece the one height (`window_tests/row_look.rs`).
    assert_eq!((CODE, THREAD_ROW, THREAD_META, THREAD_SMALL), (14.0, 15.0, 13.0, 12.0));
    assert_eq!(THREAD_ROW, PROSE, "a row of work is the size of the prose");
    assert_eq!(THREAD_ROW - CODE, 1.0, "code is a point under the title of a row");
    assert_eq!(PROSE - CODE, 1.0, "and a point under the prose");
    const { assert!(THREAD_SMALL < THREAD_META && THREAD_META < THREAD_ROW, "the small size, the small print, the row: each a step over the one before") };
    // What is not the Thread's alone was not moved: the new Thread's room, the menus, the chips and the strips docked on the field read these.
    const { assert!(META <= THREAD_META && ROW <= THREAD_ROW && ROW <= THREAD_SMALL, "the Thread's own sizes are never under the shared ones") };
    assert_eq!((ROW, META), (12.0, 11.0), "the shared sizes are what they were");
}

#[test]
fn the_row_of_a_tool_is_a_box_of_its_line_and_two_points_that_takes_one_line_of_the_prose() {
    // MENDED to the new fact (the zone of the rows, S13-01 and S13-02): the words are 15 (`THREAD_ROW`) on the line of 24 that Cursor sets them on, which is the prose's own; the
    // row's box stays the whole 26 that it was, two points over the 24 of `controls::HIT` (the least a hand finds), so the line has a point above and a point under it where it
    // had two (it was 22 in 26), and the list takes 24 of it, one line of the prose: the pitch of the rows, 28, did not move.
    assert_eq!((rich::TOOL_LINE, rich::TOOL_BOX), (24.0, 26.0));
    assert_eq!(rich::TOOL_LINE + 2.0, rich::TOOL_BOX, "the line and a point of padding above and below it");
    assert_eq!(rich::TOOL_LINE, PROSE_LINE_DRAWN, "the line of a row is the line of the prose");
    assert_eq!(rich::TOOL_BOX - 2.0, PROSE_LINE_DRAWN, "the margins of -1 leave the list one line of the prose for a row");
    const { assert!(rich::TOOL_BOX >= crate::controls::HIT, "a row that is pressed is at least what a hand finds") };
    const { assert!(THREAD_ROW <= rich::TOOL_LINE, "the words fit the line they are set on") };
}

/// A heading is set on a line of whole points, so that the rows under it stand on the grid that the lines of the prose and of a row of work stand on: GPUI draws a line at the half
/// point at the finest, and 1.3 of a size that is not whole is not.
#[test]
fn a_heading_is_set_on_a_line_of_whole_points_and_the_head_of_a_plan_on_the_line_of_a_row_of_work() {
    assert_eq!(code_blocks::HEADING_LINE, 1.3, "Cursor glass's line of a heading");
    for level in 1..=6u8 {
        let (size, line) = (code_blocks::heading_size(level), code_blocks::heading_line(level));
        assert_eq!(line.fract(), 0.0, "level {level}: a whole number of points");
        assert!((line - size * code_blocks::HEADING_LINE).abs() <= 0.5, "level {level}: the line is 1.3 of the size to the nearest point ({line} for {size})");
        assert!(line > size, "level {level}: a line is taller than its letters");
    }
    // The head of a plan is set on the line of a tool's row (24), given and not inherited. MENDED to the new fact (the zone of the rows): a size of 14 inherited the 22.4 of the
    // prose's 1.6, drawn 22.5, a line that is not whole; at 15 what a title of the row's size inherits is the 24 itself, so the line is given all the same and a size that moves again
    // cannot take the head off the whole points.
    assert_eq!(rich::TOOL_LINE.fract(), 0.0, "the line of a row of work is whole");
    assert_eq!(THREAD_ROW * PROSE_LINE, rich::TOOL_LINE, "what a title of the row's size inherits when nothing sets its line: the line that a row is given");
}

#[test]
fn the_headings_step_down_to_the_size_of_the_prose() {
    let sizes: Vec<f32> = (1..=6).map(code_blocks::heading_size).collect();
    assert!(sizes.windows(2).all(|pair| pair[0] >= pair[1]), "a lower heading is never bigger: {sizes:?}");
    assert_eq!(sizes[3], PROSE, "the fourth level and the rest are the size of the words they stand over");
    assert!(sizes[2] > PROSE, "even the third is a step over the prose");
}

/// The size of each of the first three headings is a multiple of the Thread's text, so that a heading follows the text where the text changes; the lines they are set on are whole
/// points that step down from one level to the next, and no heading is smaller, or on a shorter line, than one that is set in the text's own size would be.
#[test]
fn the_headings_are_multiples_of_the_prose_on_whole_lines_that_step_down_and_none_is_under_the_text() {
    for (at, step) in code_blocks::HEADING_STEPS.iter().enumerate() {
        let level = u8::try_from(at + 1).expect("a level of heading");
        assert_eq!(code_blocks::heading_size(level), PROSE * step, "level {level} is {step} of the text");
        assert!(*step > 1.0, "level {level} is a step over the text");
    }
    assert!(code_blocks::HEADING_STEPS.windows(2).all(|pair| pair[0] > pair[1]), "each level is a smaller multiple than the one before it: {:?}", code_blocks::HEADING_STEPS);
    let lines: Vec<f32> = (1..=6).map(code_blocks::heading_line).collect();
    assert!(lines.iter().all(|line| line.fract() == 0.0), "every line is whole points: {lines:?}");
    assert!(lines.windows(2).all(|pair| pair[0] >= pair[1]), "a lower heading is never on a taller line: {lines:?}");
    let own_line = (PROSE * code_blocks::HEADING_LINE + 0.5).floor();
    assert!(lines.iter().all(|line| *line >= own_line), "no heading is on a shorter line than a heading in the text's own size: {lines:?} against {own_line}");
    assert!((1..=6).map(code_blocks::heading_size).all(|size| size >= PROSE), "none is smaller than the text");
}
