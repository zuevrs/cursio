//! What `held_in` says of the places that turns hold: how many do, none where the folder is not there, and that looking takes no place (the dispatch of new work to a Computer asks it, to
//! count the Threads that work there).

use super::*;
use crate::testkit::scratch::Scratch;

/// `count` turns that hold a place, until the list is dropped (one dropped is one that stopped).
fn held_places(dir: &Path, count: usize) -> Vec<Place> {
    (0..count)
        .map(|_| match take(dir, MOST, false) {
            Asked::Free(place) => place,
            _ => panic!("a place was free"),
        })
        .collect()
}

#[test]
fn the_turns_that_hold_a_place_are_counted_and_the_count_takes_none() {
    let scratch = Scratch::new("places-held-in");
    let dir = scratch.create().join("places");
    assert_eq!(held_in(&dir), Some(0), "a folder that is not there holds nobody");
    let three = held_places(&dir, 3);
    assert_eq!(held_in(&dir), Some(3));
    assert_eq!(held_in(&dir), Some(3), "to look is to take nothing, so the next look says the same");
    drop(three);
    assert_eq!(held_in(&dir), Some(0), "the places are let go of, and the files stay");
    let all = held_places(&dir, 5);
    assert_eq!(held_in(&dir), Some(5), "every place that was let go of is there to be held again");
    drop(all);
}
