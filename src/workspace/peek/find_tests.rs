//! The find of a change that is looked at (b3573, `peek::find`): which places of the change say the words, which one is looked at as Enter goes through them,
//! what a row is told of them, and where the body is moved to show the one that is looked at. The model is pinned on lines and the rule of the move on numbers;
//! the bar, the keys and the body that follows are pinned in a window (`find_window_tests`).

use super::find::{Find, Marks, scroll_to};
use super::*;
use crate::find_kit::Switch;
use diff::{Diff, Hunk, Line, Side};

/// A change of these pieces, each given as the sides and the words of its lines.
fn change(pieces: &[&[(Side, &str)]]) -> Looked {
    let hunks = pieces
        .iter()
        .map(|lines| Hunk {
            head: "@@ -1,3 +1,3 @@".to_string(),
            lines: lines.iter().map(|(side, text)| Line { side: *side, text: text.to_string(), old: None, new: None }).collect(),
        })
        .collect();
    Looked::Shown(Diff { hunks, binary: false })
}

fn sample() -> Looked {
    use Side::*;
    change(&[
        &[(Context, "fn main() {"), (Removed, "    let value = 1;"), (Added, "    let value = 2;"), (Context, "}")],
        &[(Context, "// Value"), (Added, "let VALUE = value + value;"), (Note, "\\ No newline at end of file")],
    ])
}

fn asked(looked: &Looked, words: &str) -> Find {
    let mut find = Find::default();
    find.open(looked);
    find.ask(looked, words);
    find
}

#[test]
fn every_place_of_the_words_is_counted_and_the_first_is_looked_at() {
    let sample = sample();
    let find = asked(&sample, "value");
    // Two lines of the first piece say it once each; the second piece says it in a comment and three times in one line (`VALUE` and two `value`).
    assert_eq!(find.count(), 6);
    assert_eq!(find.current_hit().map(|hit| (hit.at, hit.span.clone())), Some(((0, 1), 8..13)));
    assert_eq!(find.number(), 1);
    assert!(!find.nothing_found());
}

#[test]
fn enter_goes_through_the_places_and_round_to_the_other_end() {
    let sample = sample();
    let mut find = asked(&sample, "value");
    let mut seen = Vec::new();
    for _ in 0..6 {
        seen.push(find.current_hit().map(|hit| (hit.at, hit.span.start)).unwrap());
        assert!(find.step(true));
    }
    // After the last place it is the first again, and the order is that of the change.
    assert_eq!(seen, vec![((0, 1), 8), ((0, 2), 8), ((1, 0), 3), ((1, 1), 4), ((1, 1), 12), ((1, 1), 20)]);
    assert_eq!(find.current_hit().map(|hit| hit.at), Some((0, 1)));
    // Shift and Enter from the first goes to the last.
    assert!(find.step(false));
    assert_eq!(find.current_hit().map(|hit| (hit.at, hit.span.start)), Some(((1, 1), 20)));
    assert_eq!(find.number(), 6);
}

#[test]
fn a_line_that_is_a_note_of_git_is_not_looked_in() {
    let sample = sample();
    let find = asked(&sample, "newline");
    assert_eq!(find.count(), 0, "`\\ No newline at end of file` is what git says of the file, not a line of it");
    assert!(find.nothing_found());
}

#[test]
fn words_that_are_not_asked_say_nothing_and_a_pattern_that_does_not_parse_says_so() {
    let sample = sample();
    let blank = asked(&sample, "   ");
    assert_eq!((blank.count(), blank.label().is_empty(), blank.nothing_found()), (0, true, false));
    let mut find = asked(&sample, "(");
    assert_eq!((find.count(), find.number()), (1, 1), "as plain words the bracket is in `fn main() {{`");
    find.turn(Switch::Regex, &sample);
    assert_eq!((find.count(), find.pattern_is_invalid(), find.nothing_found()), (0, true, true));
}

#[test]
fn the_switches_read_the_words_again_and_the_place_looked_at_stays_while_it_can() {
    let sample = sample();
    let mut find = asked(&sample, "value");
    find.step(true);
    find.step(true);
    assert_eq!(find.current_hit().map(|hit| hit.at), Some((1, 0)), "the comment of the second piece");
    // Capitals count: the comment (`Value`) and the name (`VALUE`) go, and the one that was looked at with them, so it is the next that is left.
    find.turn(Switch::Case, &sample);
    assert_eq!(find.count(), 4);
    assert_eq!(find.current_hit().map(|hit| (hit.at, hit.span.start)), Some(((1, 1), 12)));
    // Only whole words: `value` stands by itself in each of the places that are left.
    find.turn(Switch::Word, &sample);
    assert_eq!(find.count(), 4);
    // And a pattern, which is held to whole words as well: `val` and one letter is none of the words of the lines.
    find.turn(Switch::Regex, &sample);
    find.ask(&sample, r"val\w");
    assert_eq!(find.count(), 0);
}

#[test]
fn typing_on_keeps_the_place_that_is_looked_at_while_it_still_says_the_words() {
    let sample = sample();
    let mut find = asked(&sample, "va");
    for _ in 0..3 {
        find.step(true);
    }
    let was = find.current_hit().map(|hit| (hit.at, hit.span.start)).unwrap();
    find.ask(&sample, "val");
    assert_eq!(find.current_hit().map(|hit| (hit.at, hit.span.start)), Some(was), "one more letter did not move the body away");
    // Words that the place no longer says: the next place after it is the one that is looked at.
    find.ask(&sample, "value +");
    assert_eq!(find.count(), 1);
    assert_eq!(find.current_hit().map(|hit| hit.at), Some((1, 1)));
}

#[test]
fn a_change_that_is_read_again_keeps_the_place_and_does_not_ask_the_body_to_move() {
    use Side::*;
    let before = change(&[&[(Context, "one"), (Added, "two two"), (Context, "three")]]);
    let mut find = asked(&before, "two");
    find.step(true);
    let flag = find.reveal_flag();
    flag.set(false);
    // Another line was put in under it: the place that was looked at is the same, and the words of the new line are one more.
    let after = change(&[&[(Context, "one"), (Added, "two two"), (Context, "three"), (Added, "two more")]]);
    find.refresh(&after);
    assert_eq!(find.count(), 3);
    assert_eq!(find.current_hit().map(|hit| (hit.at, hit.span.start)), Some(((0, 1), 4)));
    assert!(!flag.get(), "what the person scrolled to is theirs: a reading again does not take the body away from it");
    // The line that it was in went: the next place after it is the one that is looked at, and the last when nothing is after it.
    let gone = change(&[&[(Context, "one"), (Context, "three"), (Added, "two more")]]);
    find.refresh(&gone);
    assert_eq!(find.current_hit().map(|hit| hit.at), Some((0, 2)));
}

#[test]
fn a_bar_that_is_shut_lights_nothing_and_the_words_stay_for_the_next_time() {
    let sample = sample();
    let mut find = asked(&sample, "value");
    assert!(find.marks((0, 1), "    let value = 1;").is_some());
    find.close();
    assert!(!find.is_open());
    assert_eq!((find.count(), find.marks((0, 1), "    let value = 1;")), (0, None));
    find.open(&sample);
    assert_eq!(find.query(), "value");
    assert_eq!(find.count(), 6);
}

#[test]
fn a_row_is_told_where_in_its_text_the_words_stand_as_the_row_draws_it() {
    use Side::*;
    let looked = change(&[&[(Added, "\tvalue\tvalue")]]);
    let mut find = asked(&looked, "value");
    // A tab is drawn as four spaces, so the second `value` is not at byte 7 but at byte 13 of what is drawn.
    let marks = find.marks((0, 0), "\tvalue\tvalue").expect("the line says it");
    assert_eq!(marks, Marks { spans: vec![4..9, 13..18], current: Some(0) });
    find.step(true);
    assert_eq!(find.marks((0, 0), "\tvalue\tvalue").map(|marks| marks.current), Some(Some(1)));
    // A line that does not say it has none.
    assert_eq!(find.marks((0, 1), "other"), None);
    assert_eq!(find.marks((1, 0), "\tvalue\tvalue"), None);
}

#[test]
fn only_the_lines_that_are_drawn_are_looked_in() {
    use Side::*;
    let many: Vec<(Side, String)> = (0..MOST_DRAWN + 40).map(|ix| (Context, format!("row {ix} word"))).collect();
    let lines: Vec<(Side, &str)> = many.iter().map(|(side, text)| (*side, text.as_str())).collect();
    let looked = change(&[&lines]);
    let find = asked(&looked, "word");
    assert_eq!(find.count(), MOST_DRAWN, "the rest of the change is not drawn, and so there is nothing on the screen to be found there");
}

#[test]
fn once_the_rest_of_the_change_is_drawn_every_line_is_looked_in_and_the_place_looked_at_stays() {
    use Side::*;
    let many: Vec<(Side, String)> = (0..MOST_DRAWN + 40).map(|ix| (Context, format!("row {ix} word"))).collect();
    let lines: Vec<(Side, &str)> = many.iter().map(|(side, text)| (*side, text.as_str())).collect();
    let looked = change(&[&lines]);
    let mut find = asked(&looked, "word");
    find.step(true);
    assert_eq!(find.count(), MOST_DRAWN);
    find.draws_all(&looked);
    assert_eq!(find.count(), MOST_DRAWN + 40, "the lines past the cut are on the screen now, so they are found");
    assert_eq!(find.current_hit().map(|hit| hit.at), Some((0, 1)), "the place that was looked at is the same");
}

#[test]
fn a_change_that_is_not_shown_has_no_place() {
    let mut find = Find::default();
    find.open(&Looked::Reading);
    find.ask(&Looked::Said("Nothing".to_string()), "a");
    assert_eq!(find.count(), 0);
    assert!(!find.step(true), "no place to go to");
}

// ---- where the body goes -------------------------------------------------------------------------------------------------------------

#[test]
fn a_row_in_view_is_left_where_it_is_and_a_row_out_of_view_goes_a_third_of_the_way_down() {
    // The view is 600 points from y = 100; a row is 20 high.
    let view = (100.0, 600.0);
    assert_eq!(scroll_to(view, (300.0, 20.0), 0.0, 5000.0), None, "in the middle of the view");
    // A row just under the head of the view is within two rows of the edge and is moved: it goes to 100 + 200 = 300.
    assert_eq!(scroll_to(view, (110.0, 20.0), 400.0, 5000.0), Some(210.0));
    // A row under the foot: it stands 1900 points under the top of the view, and goes to the third of the view, which is 1700 further on.
    assert_eq!(scroll_to(view, (2000.0, 20.0), 0.0, 5000.0), Some(1700.0));
    // At the start and at the end of the body the move stops at the end.
    assert_eq!(scroll_to(view, (110.0, 20.0), 0.0, 5000.0), None, "the body is at its start already, and the row is as high as it can be");
    assert_eq!(scroll_to(view, (2000.0, 20.0), 4900.0, 5000.0), Some(5000.0));
}

#[test]
fn a_view_with_no_size_or_a_row_with_none_is_not_moved() {
    assert_eq!(scroll_to((0.0, 0.0), (10.0, 20.0), 0.0, 100.0), None);
    assert_eq!(scroll_to((0.0, 400.0), (10.0, 0.0), 0.0, 100.0), None);
}
