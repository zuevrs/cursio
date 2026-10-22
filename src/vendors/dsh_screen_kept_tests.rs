//! What `has_screen` keeps for a second (`kept_or_look`): what a look found is not asked of the disk again inside `SCREEN_KEPT`, for the same
//! home, and is asked again after it or for another home. The clock and the disk are given, so no test waits and none reads the home of the
//! person who runs it.

use super::*;
use std::cell::Cell;

fn given(dsh_home: &str) -> HomeGiven {
    (Some(OsString::from(dsh_home)), Some(OsString::from("/Users/someone")))
}

#[test]
fn a_look_is_kept_for_a_second_and_the_disk_is_not_asked_again_inside_it() {
    let (mut slot, start) = (None, Instant::now());
    let looked = Cell::new(0);
    let look = |answer: bool| {
        looked.set(looked.get() + 1);
        answer
    };
    assert!(!kept_or_look(&mut slot, given("/a"), start, || look(false)), "the first question is a look");
    // The profile is made a moment later: it is not seen inside the second, which is what keeping is.
    assert!(!kept_or_look(&mut slot, given("/a"), start + Duration::from_millis(999), || look(true)));
    assert_eq!(looked.get(), 1, "the disk was asked once");
    // The second is over: the profile is seen, and kept in its turn.
    assert!(kept_or_look(&mut slot, given("/a"), start + SCREEN_KEPT, || look(true)));
    assert_eq!(looked.get(), 2);
    assert!(kept_or_look(&mut slot, given("/a"), start + SCREEN_KEPT + Duration::from_millis(500), || look(false)), "and kept");
    assert_eq!(looked.get(), 2);
}

#[test]
fn another_home_is_another_look_and_never_the_answer_that_was_kept_for_the_first() {
    let (mut slot, start) = (None, Instant::now());
    let looked = Cell::new(0);
    let look = |answer: bool| {
        looked.set(looked.get() + 1);
        answer
    };
    assert!(kept_or_look(&mut slot, given("/a"), start, || look(true)));
    // `DSH_HOME` is another folder: what was found in the first says nothing of it.
    assert!(!kept_or_look(&mut slot, given("/b"), start, || look(false)));
    assert_eq!(looked.get(), 2);
    // So is `HOME`, which dsh's home is found from where `DSH_HOME` is not said.
    assert!(!kept_or_look(&mut slot, (Some(OsString::from("/b")), None), start, || look(false)));
    assert_eq!(looked.get(), 3);
    // What is kept is the last home's: the first is looked at again, and is the one that answers then.
    assert!(kept_or_look(&mut slot, given("/a"), start, || look(true)));
    assert_eq!(looked.get(), 4);
}
