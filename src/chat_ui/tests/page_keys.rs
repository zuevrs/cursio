//! The page keys of a Thread as arithmetic (`scroller/jump.rs`, `scroller/wheel.rs`): how a held key counts its pages, what the one move does for a press (a page is
//! over in about 150 ms; a press on its way goes on from where it is; one the other way turns it; a hand that takes a jump takes its end away), and where the keys are
//! bound. The time is given by hand. A window draws the same (`window_tests/page_keys.rs`).

use super::jump_glide::{OPEN, PAGE, at, frames};
use crate::chat_ui::scroller::jump::Pager;
use crate::chat_ui::scroller::wheel::{Landing, Room, Wheel, page_spring};
use crate::design::springs::Glide;
use std::time::Instant;

/// A page is over in about 150 ms: the number that the spring was chosen for, at the length that a page has.
#[test]
fn a_page_is_over_in_about_a_hundred_and_fifty_milliseconds() {
    let now = Instant::now();
    let page = Glide::between(page_spring(), [0.0], [664.0], now).run();
    eprintln!("a page of 664 points: {} ms", page.as_millis());
    assert!((130..=175).contains(&page.as_millis()), "a page takes about 150 ms, not {} ms", page.as_millis());
}

/// The first press of a page key is a page, a press that comes after a pause is a page, and a press of the other key is a page: nothing is known of a key that
/// was not pressed a moment ago.
#[test]
fn a_press_after_a_pause_or_of_the_other_key_is_one_page() {
    let (mut pager, start) = (Pager::default(), Instant::now());
    assert_eq!(pager.pages(true, start), 1.0);
    assert_eq!(pager.pages(true, at(start, 250)), 1.0, "a quarter of a second later it is another press");
    assert_eq!(pager.pages(true, at(start, 900)), 1.0);
    assert_eq!(pager.pages(false, at(start, 1000)), 1.0, "the other key");
    assert_eq!(pager.pages(true, at(start, 1030)), 1.0, "and the first key again, which is a press of its own");
}

/// Two presses that come close together are two pages: a hand can tap that fast, and the first repeat of a key that is held comes later than that.
#[test]
fn two_presses_that_come_close_together_are_two_pages() {
    let (mut pager, start) = (Pager::default(), Instant::now());
    assert_eq!(pager.pages(true, start), 1.0);
    assert_eq!(pager.pages(true, at(start, 40)), 1.0, "the second is a page too");
    assert_eq!(pager.pages(true, at(start, 400)), 1.0, "and after a pause it begins again");
}

/// A key that is held gives pages at the pace of a held key: a page in 150 ms to begin with, twice as quick after 400 ms, and not a page for each repeat of the
/// keyboard, which comes every thirty milliseconds.
#[test]
fn a_key_that_is_held_goes_at_the_pace_of_a_held_key_and_not_at_the_rate_of_the_keyboard() {
    let (mut pager, start) = (Pager::default(), Instant::now());
    let mut given = vec![pager.pages(true, start), pager.pages(true, at(start, 30))];
    for ms in (60..=1000).step_by(30) {
        given.push(pager.pages(true, at(start, ms)));
    }
    let total: f32 = given.iter().sum();
    eprintln!("a key held for a second, repeating every 30 ms: {total:.2} pages, the last repeats {:.3?}", &given[given.len() - 3..]);
    assert!(given[2] > 0.15 && given[2] < 0.25, "the first repeat that counts by the pace gives what 30 ms are at a page in 150: {}", given[2]);
    assert!(given.windows(2).skip(2).all(|pair| pair[1] >= pair[0] - 0.0001), "the pace only goes up: {given:?}");
    let last = given[given.len() - 1];
    assert!((last - 0.4).abs() < 0.001, "after 400 ms it is twice as quick, and no more: {last}");
    assert!((10.0..=15.0).contains(&total), "a second of a held key is about a dozen pages (a page for each repeat would be thirty-four): {total}");
}

/// Two presses of a page key close together are one move of two pages that keeps up with them, and not a move of one page and another after it: the page keys
/// retarget as the notches of a wheel do.
#[test]
fn a_second_page_press_while_the_move_runs_goes_on_from_where_it_is() {
    let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
    assert!(wheel.tick_with(page_spring(), PAGE, OPEN, start));
    let (_, _, _) = frames(&mut wheel, start, 0, 40, &mut given);
    assert!(wheel.tick_with(page_spring(), PAGE, OPEN, at(start, 40)));
    let (places, lands, over) = frames(&mut wheel, start, 41, 600, &mut given);
    assert!((given - 2.0 * PAGE).abs() < 0.001, "both pages are given, to the last bit: {given}");
    assert!(places.iter().all(|place| *place <= 2.0 * PAGE + 0.001), "none of the frames goes past them");
    assert!(lands.is_empty(), "a page key puts the list nowhere at its end");
    let over = over.expect("the move ends");
    assert!(over < 40 + 200, "it is over about 150 ms after the second press, where a queue would end it at 300: {over}");
}

/// A page key takes the end of a jump away as a notch does: the reader is where the page put him, and not where the jump was going.
#[test]
fn a_page_in_the_middle_of_a_jump_takes_its_end_away() {
    let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
    wheel.go(2000.0, Landing::End, start);
    let (_, _, _) = frames(&mut wheel, start, 0, 40, &mut given);
    assert!(wheel.tick_with(page_spring(), PAGE, OPEN, at(start, 40)));
    let (_, lands, _) = frames(&mut wheel, start, 41, 700, &mut given);
    assert!(lands.is_empty(), "the list is not put at the end of a jump that a page took over: {lands:?}");
}

/// A page key has no room to go where the list is at that end: it is not taken, and the key is left to whoever is next.
#[test]
fn a_page_key_that_has_no_room_is_not_taken() {
    let mut wheel = Wheel::default();
    let at_the_end = Room { up: 5000.0, down: 0.0 };
    assert!(!wheel.tick_with(page_spring(), PAGE, at_the_end, Instant::now()));
    assert!(!wheel.is_going());
    let at_the_start = Room { up: 0.0, down: 5000.0 };
    assert!(!wheel.tick_with(page_spring(), -PAGE, at_the_start, Instant::now()));
    // And a page that is more than the room is the room.
    let near = Room { up: 5000.0, down: 200.0 };
    let (start, mut given) = (Instant::now(), 0.0);
    assert!(wheel.tick_with(page_spring(), PAGE, near, start));
    let (_, _, _) = frames(&mut wheel, start, 0, 600, &mut given);
    assert!((given - 200.0).abs() < 0.001, "the page goes as far as the list can: {given}");
}

/// The window's own pins of the keys: the page keys are bound in the Thread's context (the field's own are in a deeper one and win), and the field's list of the old
/// bindings still has the keys that are the field's.
#[test]
fn the_page_keys_are_the_threads_and_the_fields_own_keys_stay_the_fields() {
    use crate::keymap::table::ROWS;
    let chords = |id: &str| ROWS.iter().find(|row| row.id == id).map(|row| row.binds.iter().map(|bind| (bind.context, bind.chords.to_vec())).collect::<Vec<_>>());
    assert_eq!(chords("thread-page-up"), Some(vec![("Chat", vec!["pageup"])]));
    assert_eq!(chords("thread-page-down"), Some(vec![("Chat", vec!["pagedown"])]));
    assert_eq!(chords("thread-start"), Some(vec![("Chat", vec!["home", "cmd-shift-up"])]), "Home, and Shift-Command-Up after it (b3530)");
    assert_eq!(chords("thread-end"), Some(vec![("Chat", vec!["end", "cmd-shift-down"])]), "End, and Shift-Command-Down after it (b3531)");
    let old = include_str!("../../keymap/old_keys.txt");
    for key in ["pageup\tinput::MovePageUp\tComposer > Input", "pagedown\tinput::MovePageDown\tComposer > Input"] {
        assert!(old.lines().any(|line| line == key), "the field keeps {key}");
    }
}
