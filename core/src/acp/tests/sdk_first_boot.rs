//! The cold first boot of dsh over its SDK. The bridge answers `initialize` at once and holds `session/new` until the server is open (`dsh_sdk::wait_for_open`), so the boot of a home that was cleaned (a minute and
//! more on a quiet computer) is waited for in the session wait, and not in the `initialize` wait that the card's number and the load of the computer lengthen. The session wait is given the same here
//! (`Engine::session_within`), and a boot that goes past it is told as a start that was given up on (`slow_start_words`), the words that a Thread reads such a start by. The ACP route keeps the session wait that it always
//! had: its boot is in `initialize`. The clock is the engine's own, stepped by `Talk::later`, so nothing here waits.

use super::*;

/// A Thread of dsh on `profile` (`sdk` or `acp`) on a computer that lengthens a start `start_factor` times (`Options::start_factor`).
fn dsh(profile: &str, start_factor: u32) -> Options {
    Options { command: ["dsh", "--profile", profile].map(String::from).to_vec(), name: Some("dsh".into()), start_factor, ..chatty() }
}

/// A Thread of dsh that has answered `initialize` and asked for a session, whose server says nothing to it for `secs` seconds: the clock moves a second at a time, as the program's own ticking moves it,
/// and stops where the Thread gives up.
fn waiting_for_the_session(options: Options, secs: u64) -> Talk {
    let mut talk = Talk::new(options);
    up_with(&mut talk, json!({}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "the session was asked for");
    while talk.exit.is_none() && talk.now < Duration::from_secs(secs) {
        talk.later(Duration::from_secs(1));
        talk.ev(Ev::Tick);
    }
    talk
}

#[test]
fn a_cold_boot_of_the_sdk_is_waited_for_as_long_as_the_load_of_the_computer_lengthens_a_start() {
    // 200 s is past the 120 s that a session was always given, and inside the 360 s of a computer that is three times as busy as an ordinary day.
    let busy = waiting_for_the_session(dsh("sdk", 3), 200);
    assert_eq!(busy.exit, None, "the boot was still waited for at 200 s: {}", busy.plain());
    let usual = waiting_for_the_session(dsh("sdk", 1), 200);
    assert_eq!(usual.exit, Some(1), "on an ordinary day 120 s is all it is given: {}", usual.plain());
}

#[test]
fn the_wait_is_the_cards_two_minutes_times_the_factor_and_no_more() {
    for factor in [2, 3, 4] {
        let wait = 120 * u64::from(factor);
        let in_time = waiting_for_the_session(dsh("sdk", factor), wait - 2);
        assert_eq!(in_time.exit, None, "factor {factor}: {} s is in time", wait - 2);
        let late = waiting_for_the_session(dsh("sdk", factor), wait + 2);
        assert_eq!(late.exit, Some(1), "factor {factor}: {} s is not: {}", wait + 2, late.plain());
    }
}

#[test]
fn a_boot_that_goes_past_the_wait_is_told_as_a_start_that_was_given_up_on() {
    let mut late = waiting_for_the_session(dsh("sdk", 1), 125);
    assert_eq!(late.exit, Some(1), "{}", late.plain());
    let told = late.heard();
    let failed: Vec<String> = notes(&told).into_iter().filter(|(_, bad)| *bad).map(|(text, _)| text).collect();
    assert_eq!(failed.len(), 1, "one failure, said once: {told:?}");
    assert!(crate::thread_states::is_start_timeout(&failed[0]), "the Thread reads it as a start that did not come in time: {}", failed[0]);
    assert!(failed[0].contains("its first start can take minutes, a later one is quick"), "{}", failed[0]);
    assert!(!failed[0].contains("asked for a session"), "it is no longer said as a question of the protocol: {}", failed[0]);
}

#[test]
fn the_acp_route_keeps_the_session_wait_that_it_always_had_whatever_the_load() {
    // Its boot was in `initialize`, which the factor lengthens (`start_load`): a session that the agent says nothing to for two minutes is another matter.
    let mut busy = waiting_for_the_session(dsh("acp", 3), 125);
    assert_eq!(busy.exit, Some(1), "{}", busy.plain());
    let failed: Vec<String> = notes(&busy.heard()).into_iter().filter(|(_, bad)| *bad).map(|(text, _)| text).collect();
    assert!(failed.iter().any(|text| text.contains("said nothing for 2m after it was asked for a session")), "{failed:?}");
}
