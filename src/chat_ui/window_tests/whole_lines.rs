//! Whole points. The lines of the prose (24) and of a row of work (22, in a box of 26) are whole numbers, and everything that stands under a line stands on the grid
//! that they make; a thing that is a half point high (a heading of 19 on 1.3 is 24.7, which GPUI draws as 24.5, and the head of a plan whose title took the 22.4 that the
//! prose's 1.6 gives a size of 14, drawn 22.5) puts every row under it a half point off it, so a hairline or an edge that is on a point in one row is between two in the next.
//! A heading is set on `code_blocks::heading_line` and the head of a plan on `rich::TOOL_LINE`; the drawing is read here, in the states of `thread_scenes` and in two of its own.

use super::block_pairs::said_in;
use super::thread_dump::{Family, WIDTHS, dump, open};
use super::thread_scenes::scenes;
use super::*;

/// Whether `pt` is a whole number of points, to the thousandth.
fn whole(pt: f32) -> bool {
    (pt - pt.round()).abs() < 0.001
}

/// A heading of each of the six levels, and a long one that is set on more lines in a narrow pane than in a wide window.
const LEVELS: &str = "# One\n\n## Two\n\n### Three\n\n#### Four\n\n##### Five\n\n###### Six\n\n## A heading that says so much that it runs over more than one line in a narrow pane of the Thread, and over fewer in a wide window, as a long title does";

/// The levels of `LEVELS`, in order.
const OF_LEVELS: [u8; 7] = [1, 2, 3, 4, 5, 6, 2];

#[gpui_kit::test]
fn a_heading_is_a_whole_number_of_lines_of_its_level_and_a_line_is_a_whole_number_of_points(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = open(cx, &said_in("heading_levels", LEVELS));
    for width in WIDTHS {
        let drawn = dump(cx, handle, &view, width);
        let blocks = drawn.blocks_of(1);
        assert_eq!(blocks.len(), OF_LEVELS.len(), "{width}: a block for each heading: {:?}", blocks.iter().map(|piece| &piece.name).collect::<Vec<_>>());
        for (piece, level) in blocks.iter().zip(OF_LEVELS) {
            let line = code_blocks::heading_line(level);
            let lines = piece.height() / line;
            assert!(whole(line), "{width}: the line of level {level} is whole: {line}");
            assert!(lines >= 1.0 && whole(lines), "{width}: the heading of level {level} is {} high, which is not a whole number of its lines of {line}", piece.height());
            assert!(whole(piece.height()), "{width}: and so a whole number of points: {}", piece.height());
        }
        let long = blocks.last().expect("the long heading");
        if width == WIDTHS[0] {
            assert!(long.height() > 1.5 * code_blocks::heading_line(2), "{width}: the long heading is set on more than one line in the narrow pane: {}", long.height());
        }
    }
}

#[gpui_kit::test]
fn the_head_of_a_plan_is_one_line_of_a_row_of_work_and_two_steps_of_the_s_scale(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let scene = scenes().into_iter().find(|scene| scene.name == "plan_card").expect("the state is in the list");
    let (_guard, handle, _terminal, view) = open(cx, &scene);
    for width in WIDTHS {
        let drawn = dump(cx, handle, &view, width);
        let (title, count) = (drawn.pieces(&[Family::plain("chat-line-plan-title-")]), drawn.pieces(&[Family::plain("chat-line-plan-count-")]));
        assert!(title.len() == 1 && count.len() == 1, "{width}: the plan has its title and its count: {:?} {:?}", title, count);
        for line in [&title[0], &count[0]] {
            assert!((line.height() - rich::TOOL_LINE).abs() < 0.001, "{width}: {} is {} high, and a line of a row of work is {}", line.name, line.height(), rich::TOOL_LINE);
        }
        let ix = title[0].name.rsplit('-').next().expect("the number of the plan").to_string();
        let head = drawn.square(&format!("chat-plan-{ix}")).expect("the head of the plan is drawn");
        assert!((head.3 - (rich::TOOL_LINE + 2.0 * S2)).abs() < 0.001, "{width}: the head of the plan is {} high, a line and a step over and under it", head.3);
    }
}

/// Every heading that any of the states draws, and the title and the count of every plan, are a whole number of points high at every width.
#[gpui_kit::test]
fn every_heading_and_every_line_of_a_plan_in_every_state_is_a_whole_number_of_points_high(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (mut states, mut read) = (0, 0);
    let mut off: Vec<String> = Vec::new();
    for scene in scenes() {
        states += 1;
        let (_guard, handle, _terminal, view) = open(cx, &scene);
        for width in WIDTHS {
            let drawn = dump(cx, handle, &view, width);
            for piece in drawn.pieces(&[Family::plain("chat-heading-"), Family::plain("chat-line-plan-title-"), Family::plain("chat-line-plan-count-")]) {
                read += 1;
                if !whole(piece.height()) {
                    off.push(format!("{} @ {width}: {} is {} high", scene.name, piece.name, piece.height()));
                }
            }
        }
    }
    eprintln!("whole lines: {states} states at {} widths, {read} headings and plan lines read", WIDTHS.len());
    assert!(read > 40, "the headings and the plans of the states were read ({read} boxes)");
    assert!(off.is_empty(), "{} boxes are not a whole number of points high:\n{}", off.len(), off.join("\n"));
}
