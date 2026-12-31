//! The age that the card of an agent says is of the reading that it draws (`read_of`), as the ring's is (`Said::old`): a reading that the clock has not reached yet says none, within the ten minutes that the feed
//! allows a clock (`limits::fresh`) and past them, and the age that the place held when it opened is of the reading that it knew then, so it never stands beside the figures of another. A stand-in answers what
//! Codex tells and nothing starts; the account store is made up, and every time is told as a number of seconds from the clock of the machine, so that no test depends on the day.

use super::*;

const WHO: &str = "Codex";
const NOW: i64 = 1_800_000_000;

/// A store of accounts that is made up, with the one account `work`, in use.
fn one_account(label: &str) -> std::path::PathBuf {
    let store = crate::testkit::scratch::fresh(label);
    crate::accounts::add_in(&store, Product::Codex, "work", NOW).unwrap();
    store
}

/// What a place knew when it opened its card, for a Thread that told nothing of its account: half of the 5 hours (to reset in 50 minutes) and a tenth of the week used, the plan `pro`, told ten minutes before.
/// It is the reading, which the card says by the clock (MENDED to the new fact: the place held the words of it, and a window that had reset stayed on the card as it was told).
fn held() -> Fallback {
    let now = crate::limits::now();
    let window = |used: f32, after: i64| crate::limits::Window { used, resets_at: now + after };
    Fallback {
        told: Some(crate::limits::Limits { pools: Vec::new(), five_hour: Some(window(50.0, 3000)), week: Some(window(10.0, 4 * 86_400)), month: None, seen_at: now - 600, plan: Some("pro".to_string()) }),
        account: None,
    }
}

/// What Codex tells when it is asked: `five` per cent of the 5 hours used, resetting `resets` seconds from the clock, and stamped `stamped` seconds from it (a number below nought is a time that has passed,
/// one above is a time that the clock has not reached). The stand-in answers at once; what is held is given back when it is dropped.
fn told_at(five: f32, resets: i64, stamped: i64) -> impl Drop {
    let now = crate::limits::now();
    let told = crate::limits::Limits {
        pools: Vec::new(),
        five_hour: Some(crate::limits::Window { used: five, resets_at: now + resets }),
        week: None,
        month: None,
        seen_at: now + stamped,
        plan: Some("plus".to_string()),
    };
    let answering = crate::testkit::limits::answer_in_test(Ok(told));
    assert!(crate::limits::ask_now(WHO), "Codex is asked on the account in use");
    answering
}

fn five_of(read: &Read) -> Option<u32> {
    read.said.as_ref()?.five.as_ref().map(|part| part.percent)
}

#[test]
fn a_reading_that_the_clock_has_not_reached_says_no_age_on_the_card_as_in_the_ring_and_not_the_age_of_the_reading_its_place_knew() {
    let store = one_account("card-age-ahead");
    let _in_use = crate::testkit::accounts::accounts_dir_for_test(&store);
    let place = held();
    // What Codex tells next is stamped ahead of the clock: by two minutes, by five, and by the ten that a clock is allowed.
    for ahead in [120, 300, 600] {
        let _told = told_at(30.0, 3000, ahead);
        let read = read_of(WHO, Some(&place));
        let ring = crate::limits::said_for(WHO).expect("the ring says what Codex told");
        assert_eq!(five_of(&read), Some(30), "the card draws the reading that stands ({ahead}s ahead), and not what its place held");
        assert_eq!(five_of(&read), ring.five.as_ref().map(|part| part.percent), "the amount that the ring says");
        assert_eq!(ring.old, None, "the ring says no age of it");
        assert_eq!(read.updated, None, "and the card says none, and not the 10m that its place held of the reading it knew ({ahead}s ahead)");
    }
}

#[test]
fn a_reading_from_the_past_says_its_own_age_and_the_age_that_the_place_held_stands_with_the_figures_that_the_place_held_and_nowhere_else() {
    let store = one_account("card-age-controls");
    let _in_use = crate::testkit::accounts::accounts_dir_for_test(&store);
    let place = held();
    // Nothing told: the card draws what its place held, and the age that it held of it.
    let read = read_of(WHO, Some(&place));
    assert_eq!((five_of(&read), read.updated.as_deref()), (Some(50), Some("10m ago")));
    // A reading from the past has its own age to say, and the place's is not it.
    {
        let _past = told_at(30.0, 3000, -120);
        let read = read_of(WHO, Some(&place));
        assert_eq!(five_of(&read), Some(30));
        assert!(read.updated.is_some(), "a time that has passed has an age to say");
        assert_ne!(read.updated.as_deref(), Some("10m ago"), "and it is the reading's own");
    }
    // A reading whose windows have all reset says nothing, so the card draws the figures that its place held, and with them the age that the place held of them, whatever time the reading says.
    let _over = told_at(30.0, -60, 300);
    let read = read_of(WHO, Some(&place));
    assert_eq!((five_of(&read), read.updated.as_deref()), (Some(50), Some("10m ago")));
}

#[test]
fn a_reading_dated_ahead_that_used_nothing_is_a_zero_on_the_card_as_in_the_ring_and_one_that_has_reset_says_nothing_on_either() {
    let store = one_account("card-ahead-zero");
    let _in_use = crate::testkit::accounts::accounts_dir_for_test(&store);
    let place = held();
    let _zero = told_at(0.0, 12_630, 300);
    let read = read_of(WHO, Some(&place));
    let ring = crate::limits::said_for(WHO).expect("a window that used nothing is a figure");
    assert_eq!((five_of(&read), ring.five.map(|part| part.percent)), (Some(0), Some(0)), "the zero is the reading's, and the 50 that the place held does not take its place");
    assert_eq!(read.updated, None, "with no age, as the ring has none");
    // The same reading when its window has reset is over for both: the ring says nothing, and the card draws what its place held, which it said and the reading did not.
    let _over = told_at(0.0, -1, 300);
    assert_eq!(crate::limits::said_for(WHO), None, "the ring says nothing of a window that has reset");
    let read = read_of(WHO, Some(&place));
    assert_eq!((five_of(&read), read.updated.as_deref()), (Some(50), Some("10m ago")), "and no figure of the reading that is over");
}
