//! The well of a command's output, as arithmetic (b2030 to b2034, the study `research105a`): the numbers that a window test would need a whole Thread to
//! read. The drawing is in `window_tests/well_rule.rs` and `well_cap.rs`.

use crate::chat::Detail;
use crate::chat_ui::{CODE, S2, well};

fn out(text: &str) -> Detail {
    Detail::Output(text.to_string())
}

#[test]
fn a_well_is_capped_above_nine_lines_and_its_box_is_the_room_over_the_first_line_and_nine_whole_ones() {
    assert!(!well::capped(0) && !well::capped(1) && !well::capped(9), "nine rows or fewer stand whole, at the height of their own lines");
    assert!(well::capped(10) && well::capped(48), "ten rows or more are cut at nine");
    let line = well::line();
    assert!((line - CODE * 1.45).abs() < 0.001, "a line of the well is the code size on the 1.45 that its rows are set on: {line}");
    let lines = (well::cap() - S2) / line;
    assert!((lines - 9.0).abs() < 0.001, "the box is the room over the first line and nine whole lines, and nothing of a tenth: {lines}");
    assert!(well::cap() < 200.0, "it is lower than the 200 points that cut a line in half: {}", well::cap());
}

#[test]
fn the_count_under_a_well_is_every_line_that_is_not_in_view_and_a_row_that_says_lines_were_left_is_no_line() {
    let thirty: Vec<Detail> = (1..=30).map(|n| out(&format!("test line {n} ... ok"))).collect();
    assert_eq!(well::lines_below(&thirty, 30), 21, "thirty printed, nine in view");
    // What a long output is kept as: the head, a row that says how many were left out, and the tail. Of the first nine rows six are the head, one is that
    // row and two are the tail's: eight lines are seen, so of the fifty-six that were printed forty-eight are not.
    let mut kept: Vec<Detail> = (1..=6).map(|n| out(&format!("head {n}"))).collect();
    kept.push(Detail::Left(40));
    kept.extend((1..=10).map(|n| out(&format!("tail {n}"))));
    assert_eq!(well::lines_below(&kept, 56), 48);
    assert_eq!(well::lines_below(&thirty[..4], 30), 26, "a well that shows fewer than nine rows says what is left of the whole");
    assert_eq!(well::lines_below(&thirty, 5), 0, "never less than none");
}

#[test]
fn the_words_under_a_well_say_one_line_or_a_number_with_its_thousands() {
    assert_eq!(well::more_words(1), "1 more line");
    assert_eq!(well::more_words(12), "12 more lines");
    assert_eq!(well::more_words(1_234), "1,234 more lines");
}

#[test]
fn the_fade_shows_where_lines_lie_under_the_edge_and_goes_when_the_box_is_at_its_end() {
    assert!(well::more_below(0.0, 0.0), "a box that has not been laid out yet is taken to have more: a well that is capped holds more than it shows");
    assert!(well::more_below(120.0, 0.0), "at rest, with 120 points under the edge");
    assert!(well::more_below(120.0, -90.0), "part of the way");
    assert!(!well::more_below(120.0, -120.0), "at its end the last line is the last line: nothing to fade into");
    assert!(!well::more_below(120.0, -119.7), "a third of a point is no more lines");
    assert!(well::fade_height() < well::line(), "the fade is over the last line and no more of the well");
}
