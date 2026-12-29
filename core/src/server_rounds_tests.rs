//! The housekeeping of the standing server has no timer of its own (`start_saving`): the watch of the panes gives it a round, and makes the round itself on its own tick while the rounds are short
//! (`pace::who_takes`), so at rest the process is woken by the watch's tick and by the look of the schedules' thread, and by nothing else: the housekeeping thread was woken for each round, 0.7 times
//! a second, and is woken now for the first round and for one that had something to write. What is counted here is wakes, never the time that anything takes.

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
    // (about four and a half wakes a second in all). The rounds of the housekeeping are made on the watch's own tick now while they are short, and wake their thread no more at rest
    // (`a_server_at_rest_wakes_the_housekeeping_thread_for_the_first_round_and_for_no_other`).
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

#[test]
fn a_round_that_was_short_is_made_by_the_watch_on_its_own_tick_and_one_that_had_something_to_write_goes_to_the_thread() {
    assert_eq!(pace::who_takes(None), pace::Who::Thread, "the first round tidies what the start of the server left: the thread's");
    assert_eq!(pace::who_takes(Some(Duration::from_micros(300))), pace::Who::Watch, "a round that looked at the panes and found nothing to write");
    assert_eq!(pace::who_takes(Some(pace::SHORT_ROUND)), pace::Who::Watch, "as long as a short round may be");
    assert_eq!(pace::who_takes(Some(pace::SHORT_ROUND + Duration::from_millis(1))), pace::Who::Thread, "a round that waited on the disk: the next is the thread's");
}

#[test]
fn a_server_at_rest_wakes_the_housekeeping_thread_for_the_first_round_and_for_no_other() {
    // Two minutes of the watch's ticks with every pane quiet: a round is due every other tick (`ROUND_EVERY`), the first one tidies for a while, and every other takes a fraction of a millisecond.
    let (mut rounds, mut last) = (pace::Rounds::new(), None);
    let (mut thread, mut watch) = (0u32, 0u32);
    for at in ticks(Instant::now(), 120) {
        if !rounds.due(at) {
            continue;
        }
        match pace::who_takes(last) {
            pace::Who::Thread => thread += 1,
            pace::Who::Watch => watch += 1,
        }
        last = Some(if last.is_none() { Duration::from_millis(40) } else { Duration::from_micros(300) });
    }
    let all = thread + watch;
    eprintln!("housekeeping thread wakes in two minutes at rest: {thread} of {all} rounds (it was woken for every one of them: {:.2} a second, now {:.3})", f64::from(all) / 120.0, f64::from(thread) / 120.0);
    assert!(all >= 60, "{all} rounds in two minutes: the housekeeping is no slower than it was");
    assert!(thread <= 2, "{thread} wakes of the thread in two minutes at rest: the first round, which was long, and the one after it");
}

#[test]
fn a_round_that_waited_on_the_disk_sends_the_next_to_the_thread_and_the_one_after_a_short_round_comes_back_to_the_watch() {
    let (mut rounds, mut last) = (pace::Rounds::new(), None);
    // The durations of the rounds in the order that they are made: the first tidies, then three that look and find nothing, one that wrote the scrollback of a pane, and three that find nothing again.
    let took = [40_000u64, 200, 300, 250, 12_000, 260, 280, 240];
    let mut made = Vec::new();
    for _round in ticks(Instant::now(), 60).filter(|at| rounds.due(*at)).take(took.len()) {
        made.push(pace::who_takes(last));
        last = Some(Duration::from_micros(took[made.len() - 1]));
    }
    use pace::Who::{Thread, Watch};
    assert_eq!(made, [Thread, Thread, Watch, Watch, Watch, Thread, Watch, Watch]);
}
