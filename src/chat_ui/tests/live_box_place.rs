//! The open box of a command at work holds the last `chat::LIVE_LINES` lines of what it printed, so with each line that comes the first goes. What is told of the lines that are left out
//! says how many they are (`chat::live_told`, `live_left_out`: the card says `Show 100 of 135 lines` and not that it holds all of them), and a reader who scrolled up keeps the lines that he is at
//! while the first go (`nested_scroll::keep_place`). Each is a table of cases; none is about how a box looks.

use super::*;
use crate::chat::{Detail, LIVE_LINES, live_left_out, live_told};
use nested_scroll::{Boxes, kept_place};

fn printed(count: usize) -> Vec<Detail> {
    (1..=count).map(|n| Detail::Output(format!("line {n}"))).collect()
}

fn lines_of(told: &[Detail]) -> usize {
    told.iter().filter(|detail| matches!(detail, Detail::Output(_))).count()
}

#[test]
fn what_is_told_of_a_command_at_work_says_how_many_of_its_lines_the_box_does_not_hold() {
    let mut among_pictures = printed(130);
    among_pictures.insert(5, Detail::Output("![image](file:///tmp/a.png)".into()));
    let wide: Vec<Detail> = (1..=100).map(|n| Detail::Output(format!("{n:03} {}", "x".repeat(196)))).collect();
    // (the case, what it printed, how many lines are left out, how many are told)
    let cases: [(&str, Vec<Detail>, usize, usize); 7] = [
        ("nothing", Vec::new(), 0, 0),
        ("fewer than the box holds", printed(40), 0, 40),
        ("as many as the box holds", printed(LIVE_LINES), 0, LIVE_LINES),
        ("one more than it holds", printed(LIVE_LINES + 1), 1, LIVE_LINES),
        ("a hundred and thirty", printed(130), 30, LIVE_LINES),
        ("a picture is no line of the print", among_pictures, 30, LIVE_LINES),
        ("lines that are too wide for the letters that it holds are left out as well", wide, 40, 60),
    ];
    for (name, said, left, told) in cases {
        let kept = live_told(&said);
        assert_eq!((live_left_out(&kept), lines_of(&kept)), (left, told), "{name}");
        assert_eq!(kept.last(), said.last(), "{name}: what is told ends with the last line that was printed");
    }
    // A window that was told no gap has none: the lines that it holds are all that was printed.
    assert_eq!(live_left_out(&printed(7)), 0);
}

#[test]
fn a_box_that_a_reader_scrolled_up_in_moves_up_by_the_lines_that_went_off_its_top_and_no_further_than_its_top() {
    let line = 20.0;
    // (the case, where the box is scrolled to: 0 at its top and down to its end below zero, how many lines went off its top, where it is put)
    let cases: [(&str, f32, usize, f32); 7] = [
        ("nothing went: he stays", -200.0, 0, -200.0),
        ("one line went: the lines he is at are one line nearer the top", -200.0, 1, -180.0),
        ("three lines went", -200.0, 3, -140.0),
        ("a part of a line is kept", -205.5, 2, -165.5),
        ("the lines that he was at are gone themselves: the top", -30.0, 3, 0.0),
        ("at the top he stays at the top", 0.0, 5, 0.0),
        ("a hundred lines went at once: the top", -1500.0, 100, 0.0),
    ];
    for (name, offset, went, expected) in cases {
        assert!((kept_place(offset, went, line) - expected).abs() < 0.001, "{name}: {}", kept_place(offset, went, line));
    }
}

/// A reader at line `reading` of what a command printed, as the box shows it: what is at the top of the box is `first` and the box is scrolled to `offset` (0 at its top, below zero down to its end).
fn reading_at(first: usize, offset: f32, line: f32) -> usize {
    first + (-offset / line).round() as usize
}

#[test]
fn a_reader_stays_at_the_same_line_of_the_print_while_the_box_slides_over_it_and_is_at_the_top_when_it_has_gone() {
    let (boxes, line) = (Boxes::default(), 20.0);
    // The box begins with a hundred lines: it holds line 1 to line 100, and he is at line 51.
    let (mut printed_so_far, mut offset) = (100, -50.0 * line);
    let left_out = |count: usize| live_left_out(&live_told(&printed(count)));
    assert_eq!(boxes.went_since(0, left_out(printed_so_far)), 0, "the first time it is drawn nothing went");
    for count in 101..=170 {
        printed_so_far = count;
        let went = boxes.went_since(0, left_out(count));
        assert_eq!(went, 1, "a line came and a line went");
        offset = kept_place(offset, went, line);
        let first = count - LIVE_LINES + 1;
        let (reading, at_top) = (reading_at(first, offset, line), offset == 0.0);
        if first <= 51 {
            assert_eq!(reading, 51, "{count} lines: he is still at the same line");
        } else {
            assert!(at_top && reading == first, "{count} lines: the lines that he was at have gone, and he is at the top");
        }
    }
    assert_eq!(printed_so_far, 170);
}

#[test]
fn a_box_is_told_how_many_lines_went_since_it_was_drawn_and_forgets_it_when_its_call_is_over() {
    let boxes = Boxes::default();
    assert_eq!(boxes.went_since(3, 0), 0, "the first time");
    assert_eq!(boxes.went_since(3, 0), 0, "nothing was left out and nothing is");
    assert_eq!(boxes.went_since(3, 10), 10, "ten went");
    assert_eq!(boxes.went_since(3, 10), 0, "none since");
    assert_eq!(boxes.went_since(4, 25), 0, "another box is its own");
    assert_eq!(boxes.went_since(3, 14), 4);
    boxes.over(3);
    assert_eq!(boxes.went_since(3, 50), 0, "a box that was over is drawn as for the first time");
    assert_eq!(boxes.went_since(4, 30), 5);
}
