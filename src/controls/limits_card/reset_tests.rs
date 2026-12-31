//! The card of an agent whose place held a reading when it opened and that stays open while a window of it runs out. The place holds the reading and not the words that said it, so the card says it by the clock at each
//! frame as the ring does (`limits::said_by`, the one renderer of both): a window is gone at the second of its reset and not before, the time to a reset is what is left of it, the age is the age now, and a card whose
//! windows have all run out has no numbers and says so, and never says them as they were told. What it holds is of its own account: where the account in use is another, none of that account's numbers, state or sign
//! stands on it. Time is given to each read (`read_at`), so that no test waits; what the feed holds is said by the clock of the machine, and the readings of the feed here are made from it. Two accounts of Codex that are
//! made up, in a store of the test's own; a stand-in answers what Codex tells and nothing starts.

use super::*;

const WHO: &str = "Codex";
const NOW: i64 = 1_800_000_000;
/// The 5 hours of the reading that a place held reset this many seconds after the place opened.
const FIVE_IN: i64 = 3000;
/// And its week, four days.
const WEEK_IN: i64 = 4 * 86_400;

/// A store of accounts that is made up, with `first` (in use, being the first) and `second`.
fn two_accounts(label: &str) -> std::path::PathBuf {
    let store = crate::testkit::scratch::fresh(label);
    for name in ["first", "second"] {
        crate::accounts::add_in(&store, Product::Codex, name, NOW).unwrap();
    }
    store
}

fn turn_to(store: &std::path::Path, account: &str) {
    crate::accounts::use_profile_in(store, Product::Codex, account, NOW).unwrap();
}

/// What a place knew when it opened at `now`, for a Thread of `account`: half of the 5 hours and a tenth of the week used, the plan `pro`, told ten minutes before.
fn held(account: Option<&str>, now: i64) -> Fallback {
    let window = |used: f32, after: i64| crate::limits::Window { used, resets_at: now + after };
    let told = crate::limits::Limits { pools: Vec::new(), five_hour: Some(window(50.0, FIVE_IN)), week: Some(window(10.0, WEEK_IN)), month: None, seen_at: now - 600, plan: Some("pro".to_string()) };
    Fallback { told: Some(told), account: account.map(str::to_string) }
}

/// What Codex tells when it is asked on the account in use: `five` per cent of the 5 hours used, which reset in 50 minutes, on the plan `plan`, told just now (the 5 hours alone: a reading with no week).
fn told(five: f32, plan: &str) -> impl Drop {
    let now = crate::limits::now();
    let told = crate::limits::Limits { pools: Vec::new(), five_hour: Some(crate::limits::Window { used: five, resets_at: now + FIVE_IN }), week: None, month: None, seen_at: now, plan: Some(plan.to_string()) };
    let answering = crate::testkit::limits::answer_in_test(Ok(told));
    assert!(crate::limits::ask_now(WHO), "Codex is asked on the account in use");
    answering
}

/// The windows that the card draws a block for, in the order of the card.
fn periods(read: &Read) -> Vec<Period> {
    read.said.as_ref().map(|said| said.shares().iter().map(|share| share.period).collect()).unwrap_or_default()
}

fn five_of(read: &Read) -> Option<u32> {
    read.said.as_ref()?.five.as_ref().map(|part| part.percent)
}

fn reset_in(read: &Read) -> Option<String> {
    read.said.as_ref()?.five.as_ref().map(|part| part.resets_in.clone())
}

#[test]
fn a_card_that_stays_open_says_what_its_place_held_by_the_clock_as_the_ring_does_and_drops_a_window_at_the_second_it_resets() {
    let store = two_accounts("card-reset-clock");
    let _in_use = crate::testkit::accounts::accounts_dir_for_test(&store);
    let now = crate::limits::now();
    // The agent told nothing since: what the place held is all that the card has, and the first account that it is of is in use.
    let place = held(Some("first"), now);
    let reading = place.told.clone().expect("the place held a reading");
    // The ring says a reading in one way and so does the card, at every moment of the way, with both windows running.
    for after in [0, 600, 1800, FIVE_IN - 1] {
        let read = read_at(WHO, Some(&place), now + after);
        assert_eq!(read.said, crate::limits::said_by(&reading, now + after, crate::limits::offset_at), "{after}s on: the card says what the ring says of the reading");
        assert_eq!(periods(&read), [Period::Five, Period::Week], "{after}s on: both windows still run");
        assert!(!read.over, "{after}s on: there is something to say");
    }
    // The time to the reset is what is left of it and the age is the age now: nothing of either stays as it was when the card opened.
    let opened = read_at(WHO, Some(&place), now);
    let later = read_at(WHO, Some(&place), now + 1800);
    assert_ne!(reset_in(&opened), reset_in(&later), "the 5 hours have less time to go half an hour on");
    assert_ne!(opened.updated, later.updated, "and the reading was told longer ago");
    assert_eq!(later.updated, updated_words(reading.seen_at, now + 1800), "by the age that the ring and the page of the accounts say");
    // At the second that the 5 hours reset they are gone, and not a second before. The week goes on.
    assert_eq!(periods(&read_at(WHO, Some(&place), now + FIVE_IN - 1)), [Period::Five, Period::Week]);
    let after_five = read_at(WHO, Some(&place), now + FIVE_IN);
    assert_eq!(periods(&after_five), [Period::Week], "the 5 hours are over: the card has the week alone, and not the half of a window that has begun again");
    assert!(!after_five.over && after_five.updated.is_some());
    // When the week resets there is nothing to say: no numbers, no age beside nothing, and the card says that what it told has reset and not that nothing was read.
    let after_week = read_at(WHO, Some(&place), now + WEEK_IN);
    assert!(after_week.said.is_none(), "no window of the reading is left: {:?}", after_week.said);
    assert!(after_week.over && after_week.updated.is_none());
    assert!(!after_week.apart && after_week.ask.is_some(), "it is the account in use's card, and Codex can be asked again: the sign is there");
}

#[test]
fn a_card_of_the_account_in_use_stands_on_what_its_place_held_only_while_a_window_of_it_runs_and_a_live_reading_is_the_cards_whatever_the_place_held() {
    let store = two_accounts("card-reset-in-use");
    let _in_use = crate::testkit::accounts::accounts_dir_for_test(&store);
    let now = crate::limits::now();
    let place = held(Some("first"), now);
    let read = read_at(WHO, Some(&place), now);
    assert_eq!((five_of(&read), read.updated.is_some()), (Some(50), true), "the agent's own are gone from the feed: the place's stand in");
    // A later reading that is not complete (the 5 hours and no week) is the reading that stands: the week of the earlier one is not put beside it.
    let _later = told(30.0, "plus");
    let read = read_at(WHO, Some(&place), now);
    assert_eq!((periods(&read), five_of(&read)), (vec![Period::Five], Some(30)), "what the agent told last, and no week from the reading before");
    // The place's windows have all run out and the agent's reading is live: the card is the reading's.
    let read = read_at(WHO, Some(&place), now + WEEK_IN);
    assert_eq!((five_of(&read), read.over), (Some(30), false));
}

#[test]
fn a_card_of_another_account_that_has_run_out_has_none_of_the_account_in_uses_numbers_state_or_sign_and_the_account_back_reads_afresh() {
    let store = two_accounts("card-reset-apart");
    let _in_use = crate::testkit::accounts::accounts_dir_for_test(&store);
    let now = crate::limits::now();
    let place = held(Some("first"), now);
    // The second account comes into use and tells 80 per cent used.
    turn_to(&store, "second");
    let _second = told(80.0, "team");
    let read = read_at(WHO, Some(&place), now);
    assert_eq!((five_of(&read), read.apart, read.ask.is_none()), (Some(50), true, true), "the first's own numbers, said by the clock, and no sign");
    // Every window of the first's reading has run out: none of the second's 80 stands in their place, and the card says that what the first told has reset.
    let over = read_at(WHO, Some(&place), now + WEEK_IN);
    assert!(over.said.is_none(), "the second's numbers are not the first's: {:?}", over.said);
    assert!(over.apart && over.over && over.ask.is_none() && over.updated.is_none());
    // The first account is in use again and tells: the card reads it afresh.
    turn_to(&store, "first");
    let _first = told(35.0, "plus");
    let back = read_at(WHO, Some(&place), now + WEEK_IN);
    assert_eq!((five_of(&back), back.apart, back.over, back.ask.is_some()), (Some(35), false, false, true));
}

#[test]
fn a_reading_that_the_clock_has_not_reached_says_no_age_on_a_held_card_and_the_age_comes_when_the_clock_does() {
    let store = two_accounts("card-reset-ahead");
    let _in_use = crate::testkit::accounts::accounts_dir_for_test(&store);
    let now = crate::limits::now();
    let mut place = held(Some("first"), now);
    place.told.as_mut().expect("a reading").seen_at = now + 300;
    turn_to(&store, "second");
    let _second = told(80.0, "team");
    let read = read_at(WHO, Some(&place), now);
    assert_eq!((five_of(&read), read.updated), (Some(50), None), "the numbers are said, and no age is made up for a time that has not come");
    let read = read_at(WHO, Some(&place), now + 300);
    assert_eq!(read.updated, updated_words(now + 300, now + 300), "the age is said once the clock is at the time that the reading says");
    assert!(read.updated.is_some());
}

#[test]
fn a_plain_card_never_tells_a_person_to_press_a_sign_that_it_has_not_got() {
    let press = state_line("Claude Code", Kind::NotRead, None);
    // An agent that tells its limits on its own has no state and no sign: once the windows that it told have reset the card says so, and where none was told it does not say to press.
    assert_eq!(plain_words("Claude Code", None, None, true, false), tr!(RESET_SINCE));
    assert_ne!(plain_words("Claude Code", None, None, false, false), press);
    assert_ne!(plain_words("Claude Code", None, None, true, false), press);
    // Where there is a sign and no state the sentence about the sign stands, as it did, and a state of the agent is its own words whatever has reset.
    assert_eq!(plain_words("Codex", None, None, false, true), state_line("Codex", Kind::NotRead, None));
    assert_eq!(plain_words("Antigravity", Some(Kind::PressToRead), None, true, true), state_line("Antigravity", Kind::PressToRead, None));
}
