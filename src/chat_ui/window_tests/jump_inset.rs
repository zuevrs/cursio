//! The tripwire of the Thread's list, for a jump to a row (`MessageScrollerState::scroll_to_item_at`, which puts the list on the row at once, and `glide_to_item_at`, which makes the `Landing` of
//! a move). The list's library picks the way of a move by its direction and aborts on an offset below nothing, so what a jump is given as how far into the row to stand must reach the list as
//! nothing or more, whatever the sums behind it came to. The clamps are the whole guard, and this is what the list does with a number below nothing and with one that is no number. Where the
//! thumb of the scrollbar puts the list (`Spot`) is the same fact, and `scroller/tripwire_tests.rs` has it.

use super::jump_glide::{measured, thread, top_of};
use super::scroll_scan::{BIG, Opened, Start};
use super::*;

/// The row that every jump of this test goes to: near the start of the Thread, so that the way from its end is a long one.
const ROW: usize = 2;

/// Where the list stands once a jump to `ROW` that was given `inset` is over and the frames after it are drawn, the reader having been at the end when it began: by a cut, or by a move.
fn jumped(opened: &Opened, cx: &mut TestAppContext, inset: f32, glide: bool) -> (usize, f32) {
    opened.put(cx, Start::End);
    cx.update(|cx| {
        opened.view.update(cx, |view, cx| {
            view.list.update(cx, |list, cx| {
                if glide {
                    list.glide_to_item_at(ROW, inset, cx);
                } else {
                    list.scroll_to_item_at(ROW, inset, cx);
                }
            })
        })
    });
    opened.settle(cx, 300);
    top_of(opened, cx)
}

/// A jump that is given an inset below nothing, one that is no number and one that has no end puts the list where a jump with no inset puts it, and never above the row: the list stands
/// nothing or more into it.
#[gpui_kit::test]
fn a_jump_given_an_inset_below_nothing_or_no_number_lands_on_the_row_and_never_above_it(cx: &mut TestAppContext) {
    let opened = thread(60).open(cx, BIG);
    measured(&opened, cx);
    for glide in [false, true] {
        let plain = jumped(&opened, cx, 0.0, glide);
        assert!(plain.1 >= 0.0, "a jump with no inset stands {} points into its row (a move: {glide})", plain.1);
        for bad in [-40.0, f32::NEG_INFINITY, f32::NAN] {
            let (item, into) = jumped(&opened, cx, bad, glide);
            assert!(into >= 0.0 && into.is_finite(), "an inset of {bad} puts the list {into} points into its row (a move: {glide})");
            assert!(item == plain.0 && (into - plain.1).abs() < 0.5, "an inset of {bad} lands at {item}, {into} and a jump with none at {}, {} (a move: {glide})", plain.0, plain.1);
        }
    }
}
