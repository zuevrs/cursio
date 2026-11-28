//! The room under a list in an answer, at the number that Cursor's own code sets (the zone of the rows), read from what the window drew. The numbers themselves are
//! `tests/zone_s12_numbers.rs`.

use super::block_pairs::{pair, pairs, said_in, same};
use super::thread_dump::{WIDTHS, dump, open};
use super::*;
use crate::widgets;

/// A list between two paragraphs, and two paragraphs after it.
const STEPS: &str = "The steps:\n\n- read the loader\n- change the parser\n\nThen run the tests.\n\nAnd tell me what broke.";

#[gpui_kit::test]
fn the_paragraph_after_a_list_of_a_short_answer_stands_eighteen_under_it_at_every_width(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // An answer that is one row of the list: the list under its paragraph, and the one block of the two paragraphs after it.
    let (_guard, handle, _terminal, view) = open(cx, &said_in("zone_list_after", STEPS));
    for width in WIDTHS {
        let drawn = dump(cx, handle, &view, width);
        same(&pairs(&drawn), &[pair("prose", "list", 8.0), pair("list", "prose", 18.0)], &format!("the short answer at {width}"));
    }
}

#[gpui_kit::test]
fn the_paragraph_after_a_list_of_a_long_answer_stands_eighteen_under_it_and_a_paragraph_under_a_paragraph_stays_sixteen(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // The same blocks five times over are an answer cut into a row for each block: the two paragraphs after a list are two rows.
    let text = [STEPS; 5].join("\n\n");
    let (_guard, handle, _terminal, view) = open(cx, &said_in("zone_list_after_cut", &text));
    let mut want = Vec::new();
    for copy in 0..5 {
        if copy > 0 {
            want.push(pair("prose", "prose", 16.0));
        }
        want.extend([pair("prose", "list", 8.0), pair("list", "prose", 18.0), pair("prose", "prose", 16.0)]);
    }
    for width in WIDTHS {
        let drawn = dump(cx, handle, &view, width);
        assert!(drawn.blocks_of(1).len() > code_blocks::SPLIT_BLOCKS, "{width}: the answer is long enough to be cut into rows");
        same(&pairs(&drawn), &want, &format!("the long answer at {width}"));
    }
}
