//! The open box of a command at work is read as its lines come (`nested_scroll::let_go_after`, `follow`): it stays on its last line while the reader is at the end of it, lets go when he scrolls
//! up from it and keeps his place as lines come in, and takes the end up again when he is back at it. What the window holds of a command at work is the last `chat::LIVE_LINES` lines
//! of what it printed, and its shut row shows the last five of them (`chat::live_of`, `chat::tail_of`). Each is a table of cases; none is about how a box looks.

use super::*;
use crate::chat::{LIVE_LINES, live_of, tail_of};
use gpui_kit::ScrollHandle;
use nested_scroll::{follow, let_go_after, taken};
use std::cell::Cell;

#[test]
fn a_reader_lets_go_of_the_end_when_he_scrolls_up_and_takes_it_up_again_when_he_is_back() {
    // (the case, whether he had let go, the wheel in points with up above zero, where the wheel left the box, how far the box scrolls, whether he has let go after it)
    let most = 400.0;
    let cases: [(&str, bool, f32, f32, f32, bool); 12] = [
        ("up a page from the end lets go", false, 120.0, -280.0, most, true),
        ("a swipe of a point up lets go: a box that held on to it would hold a slow swipe at the end", false, 1.0, -399.0, most, true),
        ("up again when he has let go has still let go", true, 60.0, -100.0, most, true),
        ("down but still a page from the end has still let go", true, -40.0, -300.0, most, true),
        ("down to 5 points from the end takes the end up again", true, -40.0, -395.0, most, false),
        ("down to 8 points from the end takes it up again", true, -40.0, -392.0, most, false),
        ("down to 9 points from the end has not", true, -40.0, -391.0, most, true),
        ("down onto the end takes it up again", true, -40.0, -400.0, most, false),
        ("a wheel that went nowhere leaves him as he was: let go", true, 0.0, -200.0, most, true),
        ("a wheel that went nowhere leaves him as he was: at the end", false, 0.0, -400.0, most, false),
        ("a box that shrank under him is at its end where it ends", true, -10.0, -450.0, most, false),
        ("a box with nothing to scroll is at its end", true, -10.0, 0.0, 0.0, false),
    ];
    for (name, let_go, dy, offset, most, expected) in cases {
        assert_eq!(let_go_after(let_go, dy, offset, most), expected, "{name}");
    }
}

/// One wheel event as the ear of the box takes it (`nested_scroll::listen_live`): the box moves where it can, and says whether the reader has let go.
fn wheel(let_go: &mut bool, offset: &mut f32, most: f32, dy: f32) {
    if let Some(next) = taken(dy, 0.0, false, *offset, most) {
        *let_go = let_go_after(*let_go, dy, next, most);
        *offset = next;
    }
}

/// Whether the handle of a box was told to take its end at its next layout (`ScrollHandle::scroll_to_bottom`): the only thing that `follow` does to it. The handle keeps that as a flag of its own,
/// which its `Debug` prints, and which the layout takes and clears; `the_handle_says_that_it_was_told_to_take_the_end` checks that it still says so.
fn is_told_to_take_the_end(handle: &ScrollHandle) -> bool {
    format!("{handle:?}").contains("scroll_to_bottom: true")
}

/// One frame of the box, made by the real `nested_scroll::follow`: it is told to take its end unless the reader has let go of it, and the layout does as it was told (it puts the offset at `-most`).
/// A frame that took its end whether or not the reader had let go (`follow` without its `if !let_go.get()`) fails `a_box_follows_its_lines...` where it says that his place is kept.
fn frame(let_go: bool, offset: &mut f32, most: f32) {
    let handle = ScrollHandle::new();
    follow(&handle, &Cell::new(let_go));
    if is_told_to_take_the_end(&handle) {
        *offset = -most;
    }
}

#[test]
fn the_handle_says_that_it_was_told_to_take_the_end() {
    let handle = ScrollHandle::new();
    assert!(!is_told_to_take_the_end(&handle), "a handle that was told nothing");
    handle.scroll_to_bottom();
    assert!(is_told_to_take_the_end(&handle), "a handle that was told: if this fails the handle no longer says it, and `frame` below cannot tell a frame that follows from one that does not");
}

#[test]
fn a_box_follows_its_lines_to_the_end_until_the_reader_scrolls_up_and_keeps_his_place_until_he_is_back() {
    let (mut let_go, mut offset) = (false, 0.0_f32);
    // Lines come in and the box is on its last line each time.
    for most in [100.0, 240.0, 400.0, 420.0] {
        frame(let_go, &mut offset, most);
        assert_eq!(offset, -most, "it follows");
    }
    // A wheel down at the end moves nothing and leaves him following.
    wheel(&mut let_go, &mut offset, 420.0, -30.0);
    assert!(!let_go && offset == -420.0);
    // He scrolls up: he has let go, and the lines that come in do not move him.
    wheel(&mut let_go, &mut offset, 420.0, 30.0);
    assert!(let_go && offset == -390.0);
    for most in [440.0, 460.0] {
        frame(let_go, &mut offset, most);
        assert_eq!(offset, -390.0, "his place is kept while lines come in");
    }
    // Down again, but not to the end: still his own place.
    wheel(&mut let_go, &mut offset, 460.0, -30.0);
    assert!(let_go && offset == -420.0);
    frame(let_go, &mut offset, 480.0);
    assert_eq!(offset, -420.0);
    // Down to the end: he follows again, and the next lines carry him.
    wheel(&mut let_go, &mut offset, 480.0, -100.0);
    assert!(!let_go && offset == -480.0);
    frame(let_go, &mut offset, 500.0);
    assert_eq!(offset, -500.0);
    // Up at the top of a box that he has scrolled to its top moves nothing, and so lets go of nothing that he has not let go of.
    let (mut let_go, mut offset) = (true, 0.0_f32);
    wheel(&mut let_go, &mut offset, 500.0, 30.0);
    assert!(let_go && offset == 0.0);
}

fn lines(count: usize, width: usize) -> Vec<Detail> {
    (1..=count).map(|n| Detail::Output(format!("{n:0>width$}"))).collect()
}

#[test]
fn what_is_told_of_a_command_at_work_is_a_hundred_lines_of_which_its_shut_row_shows_the_last_five() {
    let picture = Detail::Output("![image](file:///tmp/a.png)".into());
    let mixed: Vec<Detail> = [lines(4, 10), vec![picture, Detail::Left(40), Detail::Exit(1)], lines(3, 10)].concat();
    // (the case, what the command printed, how many lines the box holds, how many the shut row shows)
    let cases: [(&str, Vec<Detail>, usize, usize); 8] = [
        ("nothing printed", Vec::new(), 0, 0),
        ("three lines are all kept by both", lines(3, 10), 3, 3),
        ("seven lines: the box has them all and the shut row five", lines(7, 10), 7, 5),
        ("a hundred lines are the whole box", lines(100, 10), 100, 5),
        ("three hundred lines: the last hundred", lines(300, 10), LIVE_LINES, 5),
        ("lines of 500 letters: 12 000 letters make 24 of them in the box, 2 000 make 4 in the row", lines(60, 500), 24, 4),
        ("a line that stands alone is kept however long it is", lines(1, 20_000), 1, 1),
        ("what is no line of the print, and a picture, is no part of either", mixed, 7, 5),
    ];
    for (name, printed, in_box, in_row) in cases {
        let (live, tail) = (live_of(&printed), tail_of(&printed));
        assert_eq!((live.len(), tail.len()), (in_box, in_row), "{name}");
        assert!(live.ends_with(&tail), "{name}: the row shows the end of what the box holds");
        let last = printed.iter().rev().find(|detail| matches!(detail, Detail::Output(line) if !line.starts_with("![")));
        assert_eq!(live.last(), last, "{name}: both end with the last line printed");
    }
}
