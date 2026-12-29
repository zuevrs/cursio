//! How long the server lets a quiet pane keep its history: two minutes with room, and ten seconds while the system says it is short of memory (`server_light.rs`, `grace_under`).
//! The panes are the server's test panes of `server_light_tests.rs` (no program, no terminal), and nothing waits: a test says what time it is.

use super::super::light_tests::{feed, numbers, pane_of};
use super::*;
use crate::memory::pressure::Pressure;

#[test]
fn a_quiet_pane_keeps_its_history_for_two_minutes_when_there_is_room() {
    assert_eq!(LIGHT_AFTER, Duration::from_secs(120));
    assert_eq!(grace_under(Pressure::Normal, LIGHT_AFTER), LIGHT_AFTER, "with room the whole grace is given");
}

#[test]
fn a_system_that_is_short_of_memory_cuts_the_grace_to_ten_seconds() {
    assert_eq!(LIGHT_AFTER_SHORT, Duration::from_secs(10));
    for pressure in [Pressure::Warn, Pressure::Critical] {
        assert_eq!(grace_under(pressure, LIGHT_AFTER), LIGHT_AFTER_SHORT, "{pressure:?}");
    }
}

#[test]
fn a_grace_that_is_shorter_already_stays_as_short() {
    let short = Duration::from_millis(50);
    for pressure in [Pressure::Normal, Pressure::Warn, Pressure::Critical] {
        assert_eq!(grace_under(pressure, short), short, "{pressure:?}: what a test asked for is not made longer");
    }
}

#[test]
fn a_pane_left_alone_for_a_minute_and_a_half_is_lightened_only_when_the_system_is_short_of_memory() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 10_000, 110, 32);
    feed(&pane, &numbers(3_000));
    let rows = lock(&pane.inner).term.history_size();
    assert!(rows > KEEP + WORTH, "there is a history to let go of ({rows} rows)");
    let after_a_minute_and_a_half = Instant::now() + Duration::from_secs(90);

    assert_eq!(server.lighten_idle_panes(after_a_minute_and_a_half, grace_under(Pressure::Normal, LIGHT_AFTER)), 0, "with room it is given two minutes");
    assert!(!lock(&pane.inner).is_light());

    assert_eq!(server.lighten_idle_panes(after_a_minute_and_a_half, grace_under(Pressure::Warn, LIGHT_AFTER)), 1, "short of memory, ten seconds were enough");
    assert!(lock(&pane.inner).is_light());
}

#[test]
fn a_pane_left_alone_for_three_minutes_is_lightened_with_room() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 10_000, 110, 32);
    feed(&pane, &numbers(3_000));
    let after_three_minutes = Instant::now() + Duration::from_secs(180);
    assert_eq!(server.lighten_idle_panes(after_three_minutes, grace_under(Pressure::Normal, LIGHT_AFTER)), 1, "the grace is over");
    assert!(lock(&pane.inner).is_light());
}
