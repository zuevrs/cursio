//! The jumps of a Thread as arithmetic (`scroller/jump.rs`, `scroller/wheel.rs`): where a jump glides and where it cuts, and what the one move does for a jump (it ends
//! on its place, to the last bit, once; a second jump goes on from where the first is; a hand takes the end of a jump away). The time is given by hand. A window draws
//! the same (`window_tests/jump_glide.rs`).

use crate::chat_ui::scroller::jump::{FAR_PAGES, Way, page_length, way};
use crate::chat_ui::scroller::wheel::{Landing, Room, Wheel, jump_spring};
use crate::design::springs::Glide;
use std::time::{Duration, Instant};

/// A list with room to go either way for a long time.
pub(super) const OPEN: Room = Room { up: 1_000_000.0, down: 1_000_000.0 };

/// The page of the lists of these tests, in points.
pub(super) const PAGE: f32 = 600.0;

pub(super) fn at(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}

/// Frames of the list every millisecond from `from` to `to`: where the list is by each of them, counted from where `*given` was, the lands that the move told (with
/// the millisecond), and the millisecond at which it said it was over.
pub(super) fn frames(wheel: &mut Wheel, start: Instant, from: u64, to: u64, given: &mut f32) -> (Vec<f32>, Vec<(u64, Landing)>, Option<u64>) {
    let (mut places, mut lands, mut over) = (Vec::new(), Vec::new(), None);
    for ms in from..=to {
        let step = wheel.step(at(start, ms));
        *given += step.by;
        places.push(*given);
        if let Some(land) = step.land {
            lands.push((ms, land));
        }
        if !step.more && over.is_none() {
            over = Some(ms);
        }
    }
    (places, lands, over)
}

/// A page is the height of the list less the margin that keeps the last line that was read in sight, and never less than half of it.
#[test]
fn a_page_is_the_height_less_a_margin_and_never_less_than_half_of_it() {
    assert_eq!(page_length(700.0), 664.0, "the reference's 36 points stay on the screen");
    assert_eq!(page_length(60.0), 30.0, "a pane of a few lines still pages: half of it");
    assert_eq!(page_length(0.0), 0.0, "a list that has not been drawn has no page");
    assert_eq!(page_length(f32::NAN), 0.0);
}

/// A jump is over in about 200 ms, at the lengths that a jump has: the number that the spring was chosen for.
#[test]
fn a_jump_is_over_in_about_two_hundred_milliseconds() {
    let now = Instant::now();
    for way in [300.0, 800.0, 3000.0, 20_000.0] {
        let jump = Glide::between(jump_spring(), [0.0], [way], now).run();
        eprintln!("a jump of {way} points: {} ms", jump.as_millis());
        assert!((150..=300).contains(&jump.as_millis()), "a jump of {way} points takes about 200 ms, not {} ms", jump.as_millis());
    }
}

/// A way of a few pages is a glide of its whole length, upwards and downwards alike.
#[test]
fn a_way_that_is_known_and_not_too_long_is_a_glide_of_its_length() {
    assert_eq!(way(0.0, 3000.0, PAGE, 12), Way::Glide { first: None, by: 3000.0 });
    assert_eq!(way(9000.0, 400.0, PAGE, 40), Way::Glide { first: None, by: -8600.0 });
    assert_eq!(way(0.0, 40.0, PAGE, 2), Way::Glide { first: None, by: 40.0 }, "two rows that are a row apart have a way of a row's height");
}

/// A way that is too short to be worth a move, and one that cannot be counted, are put on at once, as a jump always was.
#[test]
fn a_way_that_is_too_short_or_cannot_be_counted_is_a_cut() {
    assert_eq!(way(100.0, 100.5, PAGE, 1), Way::Cut, "half a point is not worth a move");
    assert_eq!(way(100.0, 100.0, PAGE, 0), Way::Cut);
    // Twenty rows cannot be 100 points: the rows that were never drawn have no height, and a way that is counted over them is not a way.
    assert_eq!(way(0.0, 100.0, PAGE, 20), Way::Cut);
    assert_eq!(way(0.0, 3000.0, 0.0, 12), Way::Cut, "a list that has not been drawn has no page to measure a way by");
    assert_eq!(way(0.0, f32::NAN, PAGE, 12), Way::Cut);
    assert_eq!(way(f32::INFINITY, 0.0, PAGE, 12), Way::Cut);
}

/// A way of more than forty pages is put one page short of its end at once, and that page is the glide: downwards and upwards alike.
#[test]
fn a_way_of_more_than_forty_pages_is_put_a_page_short_and_the_last_page_is_the_glide() {
    let forty = FAR_PAGES * PAGE;
    assert_eq!(way(0.0, forty, PAGE, 500), Way::Glide { first: None, by: forty }, "forty pages are carried whole");
    assert_eq!(way(0.0, forty + 1.0, PAGE, 500), Way::Glide { first: Some(forty + 1.0 - PAGE), by: PAGE }, "forty and a point are not");
    assert_eq!(way(50_000.0, 1_000.0, PAGE, 500), Way::Glide { first: Some(1_000.0 + PAGE), by: -PAGE }, "up: the list is put a page below the place and goes the page up");
    assert_eq!(way(0.0, 2_000_000.0, PAGE, 5000), Way::Glide { first: Some(2_000_000.0 - PAGE), by: PAGE }, "however far it is");
}

/// A jump is a move of its way that is over in about 200 ms, gives the list the way to the last bit, and tells where to put the list once: in the frame in which the
/// move is over, and not before.
#[test]
fn a_jump_gives_the_list_its_way_and_puts_it_on_its_place_once_when_it_is_over() {
    let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
    let land = Landing::Row { item: 7, inset: 4.0 };
    wheel.go(1200.0, land, start);
    assert!(wheel.is_going());
    let (places, lands, over) = frames(&mut wheel, start, 0, 500, &mut given);
    assert_eq!(places[0], 0.0, "the jump moves nothing by itself: the frames do");
    assert!(places[17] > 0.0 && places[17] < 0.7 * 1200.0, "the first frame after it has begun, and is not near the end: {}", places[17]);
    assert!(places.iter().all(|place| *place <= 1200.001), "it does not swing past its way: {places:?}");
    assert!(places.windows(2).all(|pair| pair[1] >= pair[0] - 0.0001), "and never turns back");
    assert!((given - 1200.0).abs() < 0.001, "all of the way, to the last bit: {given}");
    let over = over.expect("the move ends");
    assert!((150..=300).contains(&over), "it is over in about 200 ms, not {over}");
    assert_eq!(lands, vec![(over, land)], "the list is put on the place in the one frame in which the move ends");
    assert!(!wheel.is_going());
}

/// A second jump while the first runs the same way goes on from where the first is, at the speed it has, and ends on the second place, as the wheel's notch does.
#[test]
fn a_second_jump_the_same_way_goes_on_from_where_the_first_is_and_ends_on_its_own_place() {
    let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
    wheel.go(1200.0, Landing::Row { item: 7, inset: 0.0 }, start);
    let (_, _, _) = frames(&mut wheel, start, 0, 60, &mut given);
    let first_at = given;
    assert!(first_at > 300.0 && first_at < 1200.0, "60 ms in, the list is on its way: {first_at}");
    // The second is counted from where the list is, as the window counts it.
    let second = Landing::Row { item: 3, inset: 0.0 };
    wheel.go(2000.0, second, at(start, 60));
    let (places, lands, over) = frames(&mut wheel, start, 61, 700, &mut given);
    assert!((given - (first_at + 2000.0)).abs() < 0.001, "the list ended where the second jump said, from where it was: {given} for {}", first_at + 2000.0);
    assert!(places.windows(2).all(|pair| pair[1] >= pair[0] - 0.0001), "and never turned back on the way");
    assert_eq!(lands.iter().map(|(_, land)| *land).collect::<Vec<_>>(), vec![second], "only the second place is told");
    assert!(over.expect("the move ends") < 60 + 330, "and it is over about 200 ms after the second jump, not after both of them one after the other");
}

/// A jump the other way lets go of what was left of the move and turns the list from where it is, at rest: the rows never go on past where the jump found them.
#[test]
fn a_jump_the_other_way_turns_the_list_from_where_it_is() {
    let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
    wheel.go(1200.0, Landing::End, start);
    let (_, _, _) = frames(&mut wheel, start, 0, 60, &mut given);
    let turned_at = given;
    let back = Landing::Row { item: 2, inset: 0.0 };
    wheel.go(-500.0, back, at(start, 60));
    let (places, lands, _) = frames(&mut wheel, start, 61, 700, &mut given);
    assert!(places.iter().all(|place| *place <= turned_at + 0.001), "the rows never go on past where the jump found them: {places:?}");
    assert!((given - (turned_at - 500.0)).abs() < 0.001, "and end where the second said: {given}");
    assert_eq!(lands.iter().map(|(_, land)| *land).collect::<Vec<_>>(), vec![back]);
}

/// A hand that takes the list while a jump runs (the wheel, a finger of a pad) takes the end of the jump away: the reader is where the hand put him, and not where
/// the jump was going.
#[test]
fn a_hand_that_takes_the_list_in_the_middle_of_a_jump_takes_its_end_away() {
    for hand in ["a notch", "a pad"] {
        let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
        wheel.go(2000.0, Landing::End, start);
        let (_, _, _) = frames(&mut wheel, start, 0, 40, &mut given);
        match hand {
            "a notch" => assert!(wheel.tick(26.0, OPEN, at(start, 40))),
            _ => wheel.cancel(),
        }
        let (_, lands, _) = frames(&mut wheel, start, 41, 700, &mut given);
        assert!(lands.is_empty(), "{hand}: the list is not put at the end of a jump that a hand took over: {lands:?}");
    }
}

/// Rows that are added or taken out above the place a jump goes to move that place, and the jump does not put the list on a row that is not the one it meant: it ends
/// where its move ends. Rows after the place leave it where it is.
#[test]
fn rows_that_move_under_a_jump_take_its_end_away_only_when_they_are_before_it() {
    let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
    let land = Landing::Row { item: 7, inset: 0.0 };
    wheel.go(1200.0, land, start);
    wheel.rows_moved_from(8);
    let (_, lands, _) = frames(&mut wheel, start, 0, 500, &mut given);
    assert_eq!(lands.len(), 1, "rows after the place leave the end of the jump as it was");

    let (mut wheel, mut given) = (Wheel::default(), 0.0);
    wheel.go(1200.0, land, start);
    wheel.rows_moved_from(5);
    let (_, lands, _) = frames(&mut wheel, start, 0, 500, &mut given);
    assert!(lands.is_empty(), "rows before it take it away: {lands:?}");
    assert!((given - 1200.0).abs() < 0.001, "the move itself is given as it was");
}
