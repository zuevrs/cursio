//! What a drag inside a block of code selects (`CodePick`): the lines between the press and the pointer, as they were written; a press that goes nowhere selects nothing.

use super::*;

/// Five lines: the second has a tab, the third is blank, and the fourth ends the way a Windows file does.
fn block() -> Arc<str> {
    Arc::from("fn a() {}\n\tfn b() {}\n\nfn d() {}\r\nfn e() {}\n")
}

fn press(line: usize) -> CodePick {
    CodePick::press(7, block(), line, 1, (10.0, 10.0))
}

#[test]
fn a_drag_selects_the_lines_between_its_ends_whichever_way_it_went() {
    let mut up = press(3);
    assert!(up.dragged_to(1, (10.0, 5.0)));
    assert_eq!(up.lines(), 1..=3);
    let mut down = press(1);
    assert!(down.dragged_to(4, (10.0, 90.0)));
    assert!(down.released());
    assert_eq!(down.lines(), 1..=4);
}

#[test]
fn the_lines_are_given_as_they_were_written_with_the_tab_and_the_blank_line_and_without_the_return() {
    let mut pick = press(0);
    pick.dragged_to(4, (10.0, 80.0));
    assert_eq!(pick.words(), "fn a() {}\n\tfn b() {}\n\nfn d() {}\nfn e() {}");
    let mut part = press(1);
    part.dragged_to(3, (10.0, 60.0));
    assert_eq!(part.words(), "\tfn b() {}\n\nfn d() {}");
}

#[test]
fn a_press_that_goes_nowhere_selects_nothing_and_one_that_goes_along_its_line_selects_the_line() {
    let mut click = press(2);
    assert!(!click.dragged_to(2, (11.0, 10.5)), "the shake of a hand is no drag");
    assert!(!click.released(), "so nothing is selected");
    let mut along = press(1);
    assert!(along.dragged_to(1, (60.0, 10.0)));
    assert!(along.released());
    assert_eq!((along.lines(), along.words()), (1..=1, "\tfn b() {}".to_string()));
}

#[test]
fn the_pointer_that_comes_back_to_the_line_of_the_press_keeps_that_line_selected() {
    let mut pick = press(2);
    assert!(pick.dragged_to(4, (10.0, 70.0)));
    assert!(pick.dragged_to(2, (10.0, 12.0)));
    assert_eq!(pick.lines(), 2..=2);
    assert!(!pick.dragged_to(2, (10.0, 12.5)), "the same line again changes nothing");
}

#[test]
fn a_second_press_takes_the_line_and_a_third_all_the_lines_and_neither_goes_on_with_a_drag() {
    let two = CodePick::press(7, block(), 3, 2, (0.0, 0.0));
    assert_eq!((two.lines(), two.words()), (3..=3, "fn d() {}".to_string()));
    let mut three = CodePick::press(7, block(), 3, 3, (0.0, 0.0));
    assert_eq!(three.lines(), 0..=4);
    assert!(!three.dragged_to(1, (0.0, 50.0)), "the button is not held for what a second or a third press took");
}

#[test]
fn a_line_past_the_end_is_the_last_line_and_a_block_with_no_line_gives_no_words() {
    let mut pick = press(1);
    pick.dragged_to(99, (10.0, 900.0));
    assert_eq!(pick.lines(), 1..=4);
    assert_eq!(CodePick::press(7, Arc::from(""), 0, 2, (0.0, 0.0)).words(), "");
}

#[test]
fn the_bar_is_given_the_lines_only_once_the_button_is_up() {
    let mut pick = press(0);
    pick.dragged_to(2, (10.0, 40.0));
    assert_eq!(pick.held_words(), None, "the bar waits for the button");
    assert!(pick.released());
    assert_eq!(pick.held_words(), Some("fn a() {}\n\tfn b() {}\n".to_string()));
    assert_eq!(press(0).held_words(), None, "and a press that went nowhere has none");
}
