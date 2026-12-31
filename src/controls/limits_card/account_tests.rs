//! What the card of an agent reads of the limits is of the account that its place was of (`read_of`, `Fallback::account`): the account in use's where the place was of it or of none, and what the place held
//! when it opened where the account in use is another, said by the clock (`Fallback::said_at`). Two accounts of Codex that are made up, in a store of the test's own; a stand-in answers what Codex tells and
//! nothing starts. The card as it is drawn, with a menu that stays open while the account moves, is in `chat_ui::window_tests::thread_account_card`; what it holds when a window of it resets is in `reset_tests`.
//! (MENDED to the new fact: a place held the words that said the reading and the card drew them as they were; it holds the reading, and the card says it by the clock `now` that each read is given.)

use super::*;

const WHO: &str = "Codex";
const NOW: i64 = 1_800_000_000;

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

/// What a place knew when it opened its card for a Thread of `account`, at `now`: half of the 5 hours (to reset in 50 minutes) and a tenth of the week used, the plan `pro`, told ten minutes before.
fn held(account: Option<&str>, now: i64) -> Fallback {
    let window = |used: f32, after: i64| crate::limits::Window { used, resets_at: now + after };
    let told = crate::limits::Limits { pools: Vec::new(), five_hour: Some(window(50.0, 3000)), week: Some(window(10.0, 4 * 86_400)), month: None, seen_at: now - 600, plan: Some("pro".to_string()) };
    Fallback { told: Some(told), account: account.map(str::to_string) }
}

/// What Codex tells when it is asked on the account in use: `five` per cent of the 5 hours used, on the plan `plan`, told just now. The stand-in answers at once; what is held is given back when it is dropped.
fn told(five: f32, plan: &str) -> impl Drop {
    told_by(five, plan, 3000)
}

/// The same, with the 5 hours resetting `resets` seconds on.
fn told_by(five: f32, plan: &str, resets: i64) -> impl Drop {
    let now = crate::limits::now();
    let told = crate::limits::Limits { pools: Vec::new(), five_hour: Some(crate::limits::Window { used: five, resets_at: now + resets }), week: None, month: None, seen_at: now, plan: Some(plan.to_string()) };
    let answering = crate::testkit::limits::answer_in_test(Ok(told));
    assert!(crate::limits::ask_now(WHO), "Codex is asked on the account in use");
    answering
}

/// What a place knew when it opened its card for a Thread of `account`, of a plan with nothing used, at `now`: both windows at none, the 5 hours to reset in 3h 30m and the week in 4d 2h, the plan `pro`, told ten
/// minutes before.
fn held_unused(account: Option<&str>, now: i64) -> Fallback {
    let window = |after: i64| crate::limits::Window { used: 0.0, resets_at: now + after };
    let told = crate::limits::Limits { pools: Vec::new(), five_hour: Some(window(12_630)), week: Some(window(4 * 86_400 + 7_200)), month: None, seen_at: now - 600, plan: Some("pro".to_string()) };
    Fallback { told: Some(told), account: account.map(str::to_string) }
}

/// When the 5 hours that a card says reset: how long on, and at what time.
fn reset_of(read: &Read) -> Option<(String, String)> {
    read.said.as_ref()?.five.as_ref().map(|part| (part.resets_in.clone(), part.at.clone()))
}

fn five_of(read: &Read) -> Option<u32> {
    read.said.as_ref()?.five.as_ref().map(|part| part.percent)
}

#[test]
fn a_card_of_the_account_in_use_reads_what_the_agent_told_and_has_the_sign_and_the_same_card_of_the_other_account_reads_none_of_it() {
    let store = two_accounts("card-read-account");
    let _in_use = crate::testkit::accounts::accounts_dir_for_test(&store);
    let now = crate::limits::now();
    let _first = told(30.0, "plus");
    let place = held(Some("first"), now);
    let read = read_at(WHO, Some(&place), now);
    assert_eq!(five_of(&read), Some(30), "the first account is in use and the place was of it: what Codex told stands, in the place of what was held");
    assert_eq!(read.plan.as_deref(), Some("plus"));
    assert_ne!(read.updated.as_deref(), Some("10m ago"), "and its age is of the reading that stands");
    assert!(read.ask.is_some(), "and the sign to ask again is there");

    // The person turns to the second account, and what Codex tells is that account's: the place was of the first, and holds what it knew.
    turn_to(&store, "second");
    let _second = told(80.0, "team");
    let read = read_at(WHO, Some(&place), now);
    assert_eq!(five_of(&read), Some(50), "the numbers that the place held when it opened, not the second's 80");
    assert_eq!(read.plan.as_deref(), Some("pro"), "its plan, not the second's");
    assert_eq!(read.updated.as_deref(), Some("10m ago"), "and its age, not the second's");
    assert!(read.ask.is_none(), "and no sign: a press on it would ask the second account");
    // The same card of the second account's place reads the second's.
    let second_place = held(Some("second"), now);
    let read = read_at(WHO, Some(&second_place), now);
    assert_eq!((five_of(&read), read.plan.as_deref()), (Some(80), Some("team")));

    // The first account is in use again: the card reads afresh.
    turn_to(&store, "first");
    let _again = told(35.0, "plus");
    let read = read_at(WHO, Some(&place), now);
    assert_eq!((five_of(&read), read.plan.as_deref()), (Some(35), Some("plus")));
    assert!(read.ask.is_some());
}

#[test]
fn a_card_of_a_place_that_has_no_account_reads_the_account_in_use_as_before() {
    let store = two_accounts("card-read-none");
    let _in_use = crate::testkit::accounts::accounts_dir_for_test(&store);
    let now = crate::limits::now();
    turn_to(&store, "second");
    let _second = told(80.0, "team");
    // A Thread whose program told nothing of its account is taken to be on the one in use, with what its place held standing in only where the agent's own are gone.
    let place = held(None, now);
    let read = read_at(WHO, Some(&place), now);
    assert_eq!((five_of(&read), read.plan.as_deref()), (Some(80), Some("team")));
    assert!(read.ask.is_some());
    // A card that its place gave no numbers for (the foot of the tab list, the line of the Subscriptions page) is of no account in particular either.
    let read = read_at(WHO, None, now);
    assert_eq!((five_of(&read), read.plan.as_deref()), (Some(80), Some("team")));
    assert!(read.ask.is_some());
}

#[test]
fn a_card_of_a_plan_with_nothing_used_keeps_its_zero_its_reset_and_its_source_while_the_other_account_is_in_use_and_no_other_zero_becomes_its_figure() {
    let store = two_accounts("card-read-zero");
    let _in_use = crate::testkit::accounts::accounts_dir_for_test(&store);
    let now = crate::limits::now();
    let unused = held_unused(Some("first"), now);
    // What the ring would say of what the place held, at this moment: the zero, the reset (when, and by whose clock) and nothing else.
    let held_reset = unused.said_at(now).and_then(|said| said.five).map(|part| (part.resets_in, part.at));
    assert!(held_reset.is_some(), "a plan with nothing used still has its windows");
    // The first account is in use and tells that it used nothing: that is what the card says.
    let _first = told_by(0.0, "pro", 12_630);
    let read = read_at(WHO, Some(&unused), now);
    assert_eq!(five_of(&read), Some(0));
    assert!(read.ask.is_some(), "and it has the sign");

    // The second account comes into use and tells that it used 70 per cent, to reset in ten minutes, on another plan: the first's card holds its zero, its reset (when, and by whose clock), its plan and
    // its age, and has no sign.
    turn_to(&store, "second");
    let _second = told_by(70.0, "team", 600);
    let read = read_at(WHO, Some(&unused), now);
    assert_eq!(five_of(&read), Some(0), "the zero of the account that the card is of, not the second's 70");
    assert_eq!(reset_of(&read), held_reset, "its reset, not the second's ten minutes: the reset is of the account that the card is of");
    assert_eq!((read.plan.as_deref(), read.updated.as_deref()), (Some("pro"), Some("10m ago")), "and its plan and its age");
    assert!(read.ask.is_none(), "and no sign");
    // The card of the second account's place reads the second's, with the reset that the second told.
    let read = read_at(WHO, Some(&held_unused(Some("second"), now)), now);
    assert_eq!((five_of(&read), read.plan.as_deref()), (Some(70), Some("team")));
    assert_ne!(reset_of(&read), held_reset, "the reset that the second told, not the first's that its place held");

    // The other way: the second account tells that it used nothing, and a card of the first account's half is not that zero.
    let _zero = told_by(0.0, "team", 600);
    let read = read_at(WHO, Some(&held(Some("first"), now)), now);
    assert_eq!((five_of(&read), read.plan.as_deref(), read.updated.as_deref()), (Some(50), Some("pro"), Some("10m ago")));
    assert!(read.ask.is_none());

    // The first account is in use again and tells that it used nothing: the card reads it afresh, with the sign.
    turn_to(&store, "first");
    let _again = told_by(0.0, "pro", 12_630);
    let read = read_at(WHO, Some(&unused), now);
    assert_eq!((five_of(&read), read.plan.as_deref()), (Some(0), Some("pro")));
    assert!(read.ask.is_some());
}
