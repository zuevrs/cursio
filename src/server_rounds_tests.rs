//! The housekeeping of the standing server has no timer of its own (`start_saving`): the watch of the panes hands it a round, so at rest the process is woken by the watch's tick and by the look
//! of the schedules' thread, and by nothing else. What is counted here is wakes, never the time that anything takes.

use super::*;

/// The instants of the ticks of a watch that runs for `seconds` from `start`, each `TICK_MS` after the one before.
fn ticks(start: Instant, seconds: u64) -> impl Iterator<Item = Instant> {
    (0..seconds * 1000 / pace::TICK_MS).map(move |n| start + Duration::from_millis(n * pace::TICK_MS))
}

#[test]
fn a_round_is_handed_over_once_a_second_at_the_most_and_never_less_often_than_every_other_second() {
    let mut rounds = pace::Rounds::new();
    let handed: Vec<Instant> = ticks(Instant::now(), 120).filter(|at| rounds.due(*at)).collect();
    assert!(handed.windows(2).all(|pair| pair[1] - pair[0] >= pace::ROUND_EVERY), "no two rounds are closer than a second");
    assert!(handed.windows(2).all(|pair| pair[1] - pair[0] <= Duration::from_secs(2)), "and none is missed for long");
    assert!((60..=120).contains(&handed.len()), "{} rounds in two minutes", handed.len());
}

#[test]
fn a_tick_that_comes_too_soon_after_a_round_hands_none_and_the_first_tick_hands_one() {
    let (mut rounds, t0) = (pace::Rounds::new(), Instant::now());
    assert!(rounds.due(t0), "the first tick");
    assert!(!rounds.due(t0 + Duration::from_millis(pace::TICK_MS)), "one tick later it is too soon");
    assert!(rounds.due(t0 + pace::ROUND_EVERY), "a second after the last round it is due again");
    assert!(!rounds.due(t0 + pace::ROUND_EVERY + Duration::from_millis(1)));
}

#[test]
fn what_wakes_the_standing_server_at_rest_is_two_timers_and_comes_to_two_wakes_a_second_at_the_most() {
    // The timers that wake the process while no pane does anything and no schedule is on: the watch of the panes, and the thread of the schedules looking whether the config changed.
    // The thread of the housekeeping and the one that looked whether the server had anything left to keep each woke it once a second besides, and so did the schedules' thread
    // (about four and a half wakes a second in all).
    let timers = [Duration::from_millis(pace::TICK_MS), crate::scheduler::IDLE_TICK];
    let a_second: f64 = timers.iter().map(|every| 1.0 / every.as_secs_f64()).sum();
    assert!(a_second <= 2.0, "{a_second} wakes a second at rest");
}

#[test]
fn the_schedules_thread_looks_slowly_while_nothing_is_on_and_every_second_while_something_is() {
    let setup = crate::scheduler::Setup::standing();
    assert_eq!(setup.pause(0), crate::scheduler::IDLE_TICK);
    assert_eq!(setup.pause(1), Duration::from_secs(1));
    assert_eq!(setup.pause(5), Duration::from_secs(1));
}

#[test]
fn a_schedule_that_was_just_switched_on_is_heard_of_before_the_server_ends_for_having_nothing_to_keep() {
    assert!(crate::scheduler::IDLE_TICK < IDLE_BEFORE_EXIT, "the schedules' thread looks again before the server's wait is over");
}

#[test]
fn the_server_ends_after_the_wait_of_looks_that_found_nothing_and_one_look_that_finds_something_begins_the_wait_again() {
    let (mut since, t0) = (None, Instant::now());
    assert_eq!(empty_for(&mut since, true, t0), Duration::ZERO, "the first look that finds nothing begins the wait");
    assert_eq!(empty_for(&mut since, true, t0 + Duration::from_millis(2800)), Duration::from_millis(2800));
    assert_eq!(empty_for(&mut since, false, t0 + Duration::from_millis(3500)), Duration::ZERO, "something is kept again");
    assert_eq!(empty_for(&mut since, true, t0 + Duration::from_millis(4200)), Duration::ZERO, "and the wait begins again");
    assert!(empty_for(&mut since, true, t0 + Duration::from_millis(4200) + IDLE_BEFORE_EXIT) >= IDLE_BEFORE_EXIT);
}
