//! The line of a wait that has gone on long (`wait_ladder`): an agent that the engine says has been silent for too long (`Event::Silent`) and a start that goes on. The engine keeps the clock and the card's own
//! time, and the line says it with the ways out beside it (`Stop`, `Keep waiting`, `Open in Terminal`), even where a row of the Thread carries the work and the line would otherwise keep quiet. The data is
//! `Live`, which is told the time and reads no clock. No test here pins a word, a size or a time of the window: what is pinned is which facts make the line offer which ways out.

use crate::chat::{ChatLog, Event, Retrying};
use crate::chat_ui::live_line::{Facts, Live, Stopped, facts_for_frame, silent_words};
use crate::wait_ladder::{Wait, Way};
use std::time::{Duration, Instant};

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

/// The facts of an agent whose row is at work and that the engine says has been silent for `secs`.
fn silent_by_a_row(secs: u64) -> Facts {
    Facts { doing: Some("Running cargo test".to_string()), silent: Some(secs), ..Facts::default() }.carried(true)
}

/// The facts of a Thread whose agent is on its way up and whose start is `age` old.
fn starting_for(age: Duration) -> Option<Facts> {
    let mut log = ChatLog::default();
    log.apply(Event::Reset);
    log.apply(Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: None });
    facts_for_frame(&log, false, false, None).map(|facts| facts.began_ago(age))
}

#[test]
fn a_silence_that_the_engine_told_is_said_where_a_row_carries_the_work_with_the_ways_out() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let facts = silent_by_a_row(125);
    live.lay(Some(&facts), t0, true);
    let shown = live.lay(Some(&facts), at(t0, 300), true).line.expect("a silence is no row's words, so the line says it");
    assert_eq!(shown.line.ways, Wait::Silent.ways(), "{shown:?}");
    assert!(shown.line.stop, "the Stop is beside it: {shown:?}");
    assert!(shown.line.quiet.is_some(), "the words of the silence stand with the ways: {shown:?}");
}

#[test]
fn the_engines_silence_takes_the_place_of_the_windows_own_notice_of_a_quiet_agent() {
    let (mut live, t0) = (Live::default(), Instant::now());
    // The window's own count would say `no word for ...` after a minute of its own clock; the engine's word is the one that is said, so a person is not told twice.
    let facts = Facts { silent: Some(125), ..Facts::default() };
    live.lay(Some(&facts), t0, true);
    live.lay(Some(&facts), at(t0, 300), true);
    let shown = live.lay(Some(&facts), at(t0, 61_000), true).line.expect("the line stands");
    assert!(shown.line.ways.contains(&Way::KeepWaiting));
    assert!(shown.line.quiet.as_ref().is_some_and(|words| *words == silent_words(125)), "{shown:?}");
}

#[test]
fn what_the_engine_did_not_say_has_no_ways_out_beside_it() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let facts = Facts { silent: None, ..Facts::default() };
    live.lay(Some(&facts), t0, true);
    let shown = live.lay(Some(&facts), at(t0, 300), true).line.expect("the line of a turn at work");
    assert!(shown.line.ways.is_empty(), "{shown:?}");
    assert!(shown.line.quiet.is_none(), "{shown:?}");
}

#[test]
fn a_stop_on_its_way_and_a_turn_that_is_sent_again_have_words_of_their_own() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let stopping = Facts { stopped: Stopped::Told, ..silent_by_a_row(125) };
    let shown = live.lay(Some(&stopping), t0, true).line.expect("a stop is told in the frame that it is asked in");
    assert!(shown.line.ways.is_empty(), "a Stop that is on its way is no time for Keep waiting: {shown:?}");

    let (mut live, t0) = (Live::default(), Instant::now());
    let unheard = Facts { not_stopped: true, ..silent_by_a_row(125) };
    live.lay(Some(&unheard), t0, true);
    let shown = live.lay(Some(&unheard), at(t0, 300), true).line.expect("a Stop that was not heard is said");
    assert!(shown.line.ways.is_empty(), "{shown:?}");

    let (mut live, t0) = (Live::default(), Instant::now());
    let wait = Retrying { attempt: 1, of: 3, left: Some(8) };
    let shown = live.lay_with(Some(&silent_by_a_row(125)), Some(wait), t0, true).line.expect("a retry is told as it is");
    assert!(shown.line.ways.is_empty(), "{shown:?}");
}

/// Mended to the new fact: the door of a start was the thirtieth second here and is the tenth, as it is in the room and in the pill (`Wait::Starting.ways_at()`). The engine gives a start up by
/// itself at thirty seconds, so a door from the thirtieth came at the moment the card of a failed start took the line's place. Mended again to the new fact: the way that the line has for a start is
/// `StopWaiting`, the one that gives a start up in every place that draws it, where it was the `Stop` of a turn.
#[test]
fn a_start_that_goes_on_has_the_stop_and_the_terminal_from_ten_seconds_and_not_before() {
    let t0 = Instant::now();
    for secs in [7, 9] {
        let shown = Live::default().lay(starting_for(Duration::from_secs(secs)).as_ref(), t0, true).line.expect("a start past its quiet has its line");
        assert!(shown.line.ways.is_empty() && !shown.line.stop, "{secs} s into the start: {shown:?}");
    }
    for secs in [10, 12, 29, 30, 31, 600] {
        let shown = Live::default().lay(starting_for(Duration::from_secs(secs)).as_ref(), t0, true).line.expect("a start past its quiet has its line");
        assert_eq!(shown.line.ways, [Way::StopWaiting, Way::OpenInTerminal], "{secs} s into the start");
        assert!(shown.line.stop, "the Stop button of the line is drawn for it: {shown:?}");
    }
}

/// The three places that draw the door of a start (the line under the field of an empty Thread, the pill over the field, the line over the rows) read one clock, and it is the ladder's: at every second
/// of a start each of them offers what `wait_ladder` says and nothing else.
#[test]
fn the_three_places_of_a_start_open_their_doors_at_the_second_that_the_ladder_does() {
    use crate::chat_ui::cards::{offers_stop_waiting, offers_terminal};
    let t0 = Instant::now();
    for secs in 0..=40 {
        let age = Duration::from_secs(secs);
        let ladder = crate::wait_ladder::wait_ladder(Wait::Starting, age).ways;
        let (stop, terminal) = (ladder.contains(&Way::StopWaiting), ladder.contains(&Way::OpenInTerminal));
        assert_eq!((offers_stop_waiting(age, false, true), offers_terminal(age, false, true)), (stop, terminal), "the line under the field and the pill, {secs} s into the start");
        let shown = Live::default().lay(starting_for(age).as_ref(), t0, true).line;
        // The line over the rows comes with its quiet and says nothing before it; where it is there its ways are the ladder's.
        if let Some(shown) = shown {
            assert_eq!(shown.line.ways, ladder, "the line over the rows, {secs} s into the start");
        } else {
            assert!(ladder.is_empty() || secs < 6, "{secs} s into the start: the door has no line to stand on");
        }
    }
}

#[test]
fn a_run_of_pictures_has_no_ways_out_for_a_start_whose_clock_tells_nothing() {
    let t0 = Instant::now();
    let steady = starting_for(Duration::from_secs(90)).map(|facts| Facts { steady: true, ..facts });
    let shown = Live::default().lay(steady.as_ref(), t0, true).line.expect("the line of a picture is there from its first frame");
    assert!(shown.line.ways.is_empty() && !shown.line.stop, "{shown:?}");
}

#[test]
fn the_words_of_a_silence_carry_its_time() {
    assert!(!silent_words(130).is_empty());
    assert_ne!(silent_words(130), silent_words(250), "the time is in the words");
}
