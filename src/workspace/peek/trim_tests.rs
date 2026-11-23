//! The pairs of lines that differ only in the whitespace at their ends, and how each line of a piece is drawn while those are hidden (`trim.rs`, b3641): pinned on lines, with
//! no window. The key that hides them and the lines that are drawn are in `trim_window_tests.rs`.

use super::trim::Drawn::{Hidden, Plain, Whole};
use super::trim::*;
use crate::diff::Line;
use crate::diff::Side::{self, Added, Context, Note, Removed};

fn piece(list: &[(Side, &str)]) -> Vec<Line> {
    list.iter().enumerate().map(|(ix, (side, text))| Line { side: *side, text: text.to_string(), old: Some(ix + 1), new: Some(ix + 1) }).collect()
}

#[test]
fn an_indent_that_moved_is_hidden_and_the_lines_that_are_stand_as_unchanged() {
    let lines = piece(&[(Context, "fn f() {"), (Removed, "a;"), (Removed, "b;"), (Added, "    a;"), (Added, "    b;"), (Context, "}")]);
    let kinds = drawn(&lines);
    assert_eq!(kinds, [Whole, Hidden, Hidden, Plain, Plain, Whole]);
    assert_eq!(hidden(&kinds), 2);
}

#[test]
fn a_letter_that_changed_is_a_change_and_so_is_a_difference_inside_a_line() {
    assert_eq!(drawn(&piece(&[(Removed, "x = 1;"), (Added, "x = 2;")])), [Whole, Whole]);
    assert_eq!(drawn(&piece(&[(Removed, "a  b"), (Added, "a b")])), [Whole, Whole], "whitespace between words is a difference");
    assert_eq!(drawn(&piece(&[(Removed, "a"), (Removed, "b")])), [Whole, Whole], "lines only taken out");
    assert_eq!(drawn(&piece(&[(Added, "  a")])), [Whole], "a line only put in");
}

#[test]
fn of_two_lines_put_in_the_one_that_says_the_same_is_hidden_and_the_other_is_shown() {
    let kinds = drawn(&piece(&[(Removed, "a"), (Removed, "b"), (Added, "  a"), (Added, "c")]));
    assert_eq!(kinds, [Hidden, Whole, Plain, Whole]);
    // Lines that changed places are paired as far as they can be, and the rest is shown.
    let swapped = drawn(&piece(&[(Removed, "a"), (Removed, "b"), (Added, "b"), (Added, "a")]));
    assert_eq!(swapped, [Hidden, Whole, Whole, Plain]);
}

#[test]
fn a_line_end_that_became_another_and_a_blank_line_that_lost_its_spaces_are_hidden() {
    assert_eq!(drawn(&piece(&[(Removed, "a\r"), (Added, "a")])), [Hidden, Plain]);
    assert_eq!(drawn(&piece(&[(Removed, "    "), (Added, "")])), [Hidden, Plain]);
    assert_eq!(drawn(&piece(&[(Removed, "\ta"), (Added, "a  ")])), [Hidden, Plain], "the start and the end both");
}

#[test]
fn the_end_of_the_file_between_two_runs_breaks_them_and_the_lines_around_it_are_shown() {
    let lines = piece(&[(Removed, "a"), (Note, "\\ No newline at end of file"), (Added, "a")]);
    assert_eq!(drawn(&lines), [Whole, Whole, Whole]);
    assert_eq!(hidden(&drawn(&lines)), 0);
}

#[test]
fn a_run_that_is_very_long_is_shown_as_git_gave_it() {
    let mut lines: Vec<(Side, String)> = (0..401).map(|n| (Removed, format!("line {n}"))).collect();
    lines.extend((0..401).map(|n| (Added, format!("  line {n}"))));
    let lines: Vec<Line> = lines.into_iter().map(|(side, text)| Line { side, text, old: None, new: None }).collect();
    assert!(drawn(&lines).iter().all(|kind| *kind == Whole));
    let short: Vec<Line> = lines.iter().take(400).cloned().chain(lines.iter().skip(401).take(400).cloned()).collect();
    assert_eq!(hidden(&drawn(&short)), 400, "a run of 400 is paired");
}

#[test]
fn the_copies_for_drawing_have_the_unchanged_lines_made_so_and_none_where_nothing_is_hidden() {
    let lines = piece(&[(Context, "x"), (Removed, "a"), (Added, " a"), (Added, "new")]);
    let kinds = drawn(&lines);
    let copies = copies(&lines, &kinds);
    assert_eq!(copies.len(), 4);
    assert_eq!((copies[2].side, copies[2].text.as_str(), copies[2].new), (Context, " a", Some(3)), "the line that is stands as one that did not change, with its place");
    assert_eq!(copies[3].side, Added, "the line that was put in is still one");
    assert_eq!(pick(&copies, 2, &lines[2]).side, Context);
    assert_eq!(pick(&[], 2, &lines[2]).side, Added, "no copies: the line itself");
    assert!(super::trim::copies(&piece(&[(Removed, "a"), (Added, "b")]), &[Whole, Whole]).is_empty());
    // A row of the side by side view has nothing where the line is not drawn.
    assert_eq!(cell(&kinds, &copies, Some((1, &lines[1]))), None);
    assert_eq!(cell(&kinds, &copies, Some((2, &lines[2]))).map(|(ix, line)| (ix, line.side)), Some((2, Context)));
    assert_eq!(cell(&kinds, &copies, None), None);
}
