//! The card going from one tile to the next (`hand_over.rs`), as numbers: which looks of the pointer give the card its new tile, and what the card's content does while
//! it goes.

use super::hand_over::*;
use std::time::Duration;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// Looks of the pointer as `(milliseconds, tile)`, with the card on tile `open`: the tiles the card was given, in order.
fn given(open: Option<usize>, looks: &[(u64, Option<usize>)]) -> Vec<usize> {
    let mut intent = Intent::default();
    looks.iter().filter_map(|&(now, slot)| intent.over(slot, open, now)).collect()
}

#[test]
fn a_pointer_that_stays_on_a_tile_for_the_intent_has_the_card_there_and_one_that_has_not_does_not() {
    assert_eq!(INTENT, 60, "the pointer is on a tile for 60 ms before the card goes to it");
    assert_eq!(given(Some(0), &[(0, Some(1)), (59, Some(1))]), Vec::<usize>::new(), "59 ms is a hand on its way");
    assert_eq!(given(Some(0), &[(0, Some(1)), (60, Some(1))]), vec![1], "60 ms is a hand that stopped");
    assert_eq!(given(Some(0), &[(0, Some(1)), (30, Some(1)), (95, Some(1))]), vec![1], "a late look gives it too, once");
}

#[test]
fn a_hand_that_goes_along_the_tiles_has_the_card_of_the_one_it_stops_on_and_of_none_it_passes() {
    // Tiles 1, 2 and 3 are crossed at 40 ms each; the hand stops on 4.
    let along = [(0, Some(1)), (40, Some(2)), (80, Some(3)), (120, Some(4)), (180, Some(4))];
    assert_eq!(given(Some(0), &along), vec![4]);
    // A look on no tile, between two tiles, begins the wait again.
    let gap = [(0, Some(1)), (40, None), (50, Some(1)), (100, Some(1))];
    assert_eq!(given(Some(0), &gap), Vec::<usize>::new(), "50 ms on the tile, a gap, 50 ms again: neither is 60");
    assert_eq!(given(Some(0), &[(0, Some(1)), (40, None), (50, Some(1)), (110, Some(1))]), vec![1], "60 ms after it came back");
}

#[test]
fn a_hand_that_goes_back_to_the_tile_of_the_card_or_onto_the_card_changes_nothing() {
    // On the tile the card is on: nothing to wait for, however long.
    assert_eq!(given(Some(2), &[(0, Some(2)), (500, Some(2))]), Vec::<usize>::new());
    // Away to another tile and back to the card's own before the 60 ms are over: the other tile has no card.
    assert_eq!(given(Some(2), &[(0, Some(3)), (30, Some(2)), (70, Some(2))]), Vec::<usize>::new());
    // Onto the card: the pointer is on no tile.
    assert_eq!(given(Some(2), &[(0, Some(3)), (30, None), (200, None)]), Vec::<usize>::new());
    let mut intent = Intent::default();
    intent.over(Some(3), Some(2), 0);
    intent.over(None, Some(2), 30);
    assert_eq!(intent.wait(30), None, "and nothing is waited on");
}

#[test]
fn a_tile_with_no_card_open_is_a_wait_like_any_other_and_the_wait_is_counted_down() {
    let mut intent = Intent::default();
    assert_eq!(intent.wait(0), None, "nothing is waited on at first");
    assert_eq!(intent.over(Some(1), Some(0), 100), None);
    assert_eq!(intent.wait(100), Some(60));
    assert_eq!(intent.wait(130), Some(30));
    assert_eq!(intent.wait(160), Some(0), "due: look for the pointer now");
    assert_eq!(intent.wait(400), Some(0), "and still due until it is looked for");
    assert_eq!(intent.over(Some(1), Some(0), 160), Some(1));
    assert_eq!(intent.wait(160), None, "the card went: nothing is waited on");
    // The tile the pointer moves on to is waited on from the moment it comes onto it.
    assert_eq!(intent.over(Some(2), Some(1), 200), None);
    assert_eq!(intent.wait(200), Some(60));
    assert_eq!(intent.over(Some(3), Some(1), 230), None);
    assert_eq!(intent.wait(230), Some(60), "a new tile begins again");
    intent.forget();
    assert_eq!(intent.wait(230), None);
}

#[test]
fn the_card_that_stands_goes_out_and_then_the_card_that_comes_comes_in_over_the_fast_time() {
    assert_eq!(OUT + IN, crate::widgets::Motion::FAST, "the two halves are the one time of a small thing");
    assert_eq!(phase(ms(0), 1.0), Phase::Out(1.0), "the card that stood is whole at the start");
    assert!(matches!(phase(ms(25), 1.0), Phase::Out(o) if o > 0.0 && o < 1.0));
    assert_eq!(phase(ms(50), 1.0), Phase::In(0.0), "at the turn nothing of it is drawn, and none of the other yet");
    assert!(matches!(phase(ms(75), 1.0), Phase::In(o) if o > 0.0 && o < 1.0));
    assert_eq!(phase(ms(100), 1.0), Phase::Done);
    assert_eq!(phase(ms(900), 1.0), Phase::Done);
}

#[test]
fn what_goes_does_not_come_back_and_what_comes_does_not_go_so_nothing_flashes() {
    for level in [1.0, 0.6, 0.2] {
        let (mut out, mut came) = (level, 0.0);
        for at in 0..100 {
            match phase(ms(at), level) {
                Phase::Out(o) => {
                    assert!((0.0..=level).contains(&o), "{at} ms, level {level}: {o}");
                    assert!(o <= out + 1e-6, "{at} ms, level {level}: the card that goes only fades ({o} after {out})");
                    out = o;
                    assert!(at < 50, "{at} ms: it goes in the first half");
                }
                Phase::In(o) => {
                    assert!((0.0..=1.0).contains(&o), "{at} ms: {o}");
                    assert!(o >= came - 1e-6, "{at} ms: the card that comes only grows ({o} after {came})");
                    came = o;
                    assert!(at >= 50, "{at} ms: it comes in the second half");
                }
                Phase::Done => panic!("{at} ms: the hand-over is not over before 100 ms"),
            }
        }
        assert!(out < level * 0.1, "level {level}: what goes is nearly gone by the turn: {out}");
        assert!(came > 0.9, "what comes is nearly whole at the end: {came}");
    }
}

#[test]
fn a_card_that_was_still_coming_in_goes_on_from_where_it_was() {
    assert_eq!(phase(ms(0), 0.4), Phase::Out(0.4), "the card that goes begins at the opacity it had, not at 1");
    assert!(matches!(phase(ms(40), 0.4), Phase::Out(o) if o < 0.4));
    assert_eq!(phase(ms(50), 0.4), Phase::In(0.0));
}

#[test]
fn it_goes_slowly_at_first_and_comes_quickly_at_first() {
    // Halfway through its half, what goes has lost less than half of what it had, and what comes has more than half of what it will have.
    assert!(matches!(phase(ms(25), 1.0), Phase::Out(o) if o > 0.5), "{:?}", phase(ms(25), 1.0));
    assert!(matches!(phase(ms(75), 1.0), Phase::In(o) if o > 0.5), "{:?}", phase(ms(75), 1.0));
}
