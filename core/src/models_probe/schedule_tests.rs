//! The timetable of the reads (`schedule::next`) against a clock that is made up: the order, the gaps, the one retry, the Thread that streams. A made-up window plays the part of the store:
//! each agent has a script of how its reads end, and the clock moves by what the timetable says to wait.

use super::schedule::*;
use std::time::Duration;

const fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// How one read of an agent ends: after how long, and whether it gave a list.
#[derive(Clone, Copy)]
struct Went {
    took: Duration,
    ok: bool,
}

struct Agent {
    key: &'static str,
    /// How each of its reads goes, the first first; the last one stands for every read after it.
    script: Vec<Went>,
    state: State,
    tries: u8,
    failed_at: Option<Duration>,
}

/// What the made-up window did: when each read started and ended, and which.
#[derive(Debug, PartialEq, Eq)]
struct Day {
    starts: Vec<(Duration, &'static str)>,
    ends: Vec<(Duration, &'static str)>,
}

/// Plays the timetable from the first paint until it says `Idle` (or `limit` is reached), with `busy` the stretches in which a Thread streams.
fn play(mut agents: Vec<Agent>, busy: &[(Duration, Duration)], limit: Duration) -> Day {
    let (mut now, mut last_end): (Duration, Option<Duration>) = (Duration::ZERO, None);
    let mut running: Option<(usize, Duration)> = None;
    let mut day = Day { starts: Vec::new(), ends: Vec::new() };
    while now <= limit {
        // A read that is over by now ends, at the moment it ended and not at the moment the window looked.
        if let Some((at, ends)) = running.filter(|(_, ends)| *ends <= now) {
            let agent = &mut agents[at];
            let went = agent.script[(agent.tries as usize - 1).min(agent.script.len() - 1)];
            day.ends.push((ends, agent.key));
            last_end = Some(ends);
            running = None;
            if went.ok || agent.tries >= MOST_TRIES {
                agent.state = State::Settled;
            } else {
                agent.failed_at = Some(ends);
                agent.state = State::Failed { tries: agent.tries, ago: now.saturating_sub(ends) };
            }
        }
        for agent in &mut agents {
            if let (State::Failed { tries, .. }, Some(at)) = (agent.state, agent.failed_at) {
                agent.state = State::Failed { tries, ago: now.saturating_sub(at) };
            }
        }
        let moment = Moment { since_paint: now, since_last_end: last_end.map(|end| now.saturating_sub(end)), busy: busy.iter().any(|(from, to)| *from <= now && now < *to) };
        let candidates: Vec<Candidate> = agents.iter().map(|agent| Candidate { key: agent.key, state: agent.state }).collect();
        match next(&moment, &candidates) {
            Next::Start(key) => {
                let at = agents.iter().position(|agent| agent.key == key).expect("an agent of the day");
                let agent = &mut agents[at];
                agent.tries += 1;
                agent.state = State::Reading;
                let went = agent.script[(agent.tries as usize - 1).min(agent.script.len() - 1)];
                running = Some((at, now + went.took));
                day.starts.push((now, key));
            }
            Next::Wait(left) => now += left,
            Next::Idle => break,
        }
    }
    day
}

fn agent(key: &'static str, script: &[(u64, bool)]) -> Agent {
    Agent { key, script: script.iter().map(|(took, ok)| Went { took: secs(*took), ok: *ok }).collect(), state: State::Unasked, tries: 0, failed_at: None }
}

#[test]
fn reads_start_in_the_windows_order_one_at_a_time_with_a_gap_after_each_and_never_before_the_head_start() {
    let day = play(vec![agent("claude", &[(2, true)]), agent("codex", &[(7, true)]), agent("opencode", &[(1, true)]), agent("pi", &[(0, true)])], &[], secs(600));
    let order: Vec<&str> = day.starts.iter().map(|(_, key)| *key).collect();
    assert_eq!(order, ["claude", "codex", "opencode", "pi"], "the window's order");
    assert_eq!(day.starts[0].0, HEAD_START, "the first read starts when the head start is over, and not before");
    assert_eq!(day.ends.len(), 4, "every read ended");
    for ix in 1..day.starts.len() {
        let (start, before_end) = (day.starts[ix].0, day.ends[ix - 1].0);
        assert!(start >= before_end + GAP, "read {ix} started at {start:?}, {} after the last one ended at {before_end:?}", GAP.as_secs());
        assert!(start >= before_end, "one at a time: {day:?}");
    }
}

#[test]
fn a_read_that_failed_is_asked_once_more_after_the_pause_and_a_second_failure_is_left_to_a_person() {
    let day = play(vec![agent("codex", &[(1, false)]), agent("claude", &[(2, true)])], &[], secs(3_600));
    let order: Vec<&str> = day.starts.iter().map(|(_, key)| *key).collect();
    assert_eq!(order, ["codex", "claude", "codex"], "the agent that was never asked goes before the retry, the retry comes once, and a third try is nobody's but a person's: {day:?}");
    let (first_failed, retried) = (day.ends[0].0, day.starts[2].0);
    assert!(retried >= first_failed + RETRY_PAUSE, "the retry waits the pause: failed at {first_failed:?}, asked again at {retried:?}");
    assert!(retried < first_failed + RETRY_PAUSE + secs(10), "and does not wait much longer than that: {retried:?}");
}

#[test]
fn a_retry_that_succeeds_ends_it_and_nothing_is_asked_after_it() {
    let day = play(vec![agent("codex", &[(1, false), (3, true)])], &[], secs(3_600));
    assert_eq!(day.starts.iter().map(|(_, key)| *key).collect::<Vec<_>>(), ["codex", "codex"]);
    assert_eq!(day.ends.len(), 2);
}

#[test]
fn nothing_starts_while_a_thread_streams_and_the_window_looks_again_soon_after_it_stops() {
    let day = play(vec![agent("claude", &[(1, true)])], &[(secs(0), secs(20))], secs(600));
    let start = day.starts[0].0;
    assert!(start >= secs(20), "not while the Thread streams: {start:?}");
    assert!(start < secs(20) + RECHECK + RECHECK, "and soon after: {start:?}");
}

#[test]
fn a_read_that_goes_on_holds_every_other_back_and_an_unasked_agent_goes_before_a_retry_that_is_due() {
    let held_back = [Candidate { key: "a", state: State::Reading }, Candidate { key: "b", state: State::Unasked }];
    let late = Moment { since_paint: secs(100), since_last_end: None, busy: false };
    assert_eq!(next(&late, &held_back), Next::Wait(RECHECK));
    let both = [Candidate { key: "retry", state: State::Failed { tries: 1, ago: secs(100) } }, Candidate { key: "new", state: State::Unasked }];
    assert_eq!(next(&late, &both), Next::Start("new"), "the agent that was never asked, whatever the pause of the other");
}

#[test]
fn the_wait_is_the_longest_of_the_head_start_the_gap_and_the_pause() {
    let failed = [Candidate { key: "a", state: State::Failed { tries: 1, ago: secs(10) } }];
    let moment = Moment { since_paint: secs(3), since_last_end: Some(secs(1)), busy: false };
    assert_eq!(next(&moment, &failed), Next::Wait(RETRY_PAUSE - secs(10)), "the pause has most left");
    let unasked = [Candidate { key: "a", state: State::Unasked }];
    assert_eq!(next(&moment, &unasked), Next::Wait(GAP - secs(1)), "the gap has most left (the head start has one second)");
    let first = Moment { since_paint: secs(1), since_last_end: None, busy: false };
    assert_eq!(next(&first, &unasked), Next::Wait(HEAD_START - secs(1)));
    let at_once = Moment { since_paint: HEAD_START, since_last_end: Some(GAP), busy: false };
    assert_eq!(next(&at_once, &unasked), Next::Start("a"), "to the second, it starts");
}

#[test]
fn what_is_settled_or_a_persons_is_never_started_and_nothing_to_read_is_idle() {
    let moment = Moment { since_paint: secs(1_000), since_last_end: None, busy: false };
    assert_eq!(next(&moment, &[]), Next::Idle);
    assert_eq!(next(&moment, &[Candidate { key: "a", state: State::Settled }]), Next::Idle);
    // A read that failed as many times as the window tries by itself is no state of the timetable (`models_probe::standing` says Settled for it), and a state that says so is not asked.
    let spent = [Candidate { key: "a", state: State::Failed { tries: MOST_TRIES, ago: secs(1_000) } }];
    assert_eq!(next(&moment, &spent), Next::Idle);
}
