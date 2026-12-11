//! The live line says the work once (b2032, R01 of the study of how an agent's work is said): while the newest row of the Thread (a thought, or the call that goes
//! on) is at work and shimmers, the line under it keeps quiet and keeps its room, and it speaks only where no row can: in the first moments of a turn, in the
//! gap between two calls, and for a wait, a Stop that was not heard, a silence or a retry, which are no row's words. The pill at the field stays. The data is
//! `Live`, which is told the time and reads no clock; `window_tests::say_it_once` draws it.

use crate::chat::Retrying;
use crate::chat_ui::live_line::{Facts, Live, ROOM};
use std::time::{Duration, Instant};

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

/// The facts of an agent that does `doing` while a row of the Thread, which is drawn, says it by its own shimmer.
fn by_a_row(doing: &str) -> Facts {
    Facts { doing: Some(doing.to_string()), ..Facts::default() }.carried(true)
}

/// The facts of the gap between two calls: the agent is at work and no row is, and the last row is the result of the call that ended, so the line says
/// what the turn knows then. MENDED to the new fact (fix450, his A937c): these facts were `Facts::default()`, which says `Working`; the gap says `Planning next moves`.
fn in_the_gap() -> Facts {
    Facts { doing: Some("Planning next moves".to_string()), ..Facts::default() }
}

#[test]
fn a_start_is_no_rows_work_and_the_line_of_a_turn_that_goes_on_is() {
    assert!(!Facts { start: true, ..Facts::default() }.carried(true).carried, "a start has no row to say it");
    assert!(Facts::default().carried(true).carried);
    assert!(!Facts::default().carried(false).carried);
}

#[test]
fn while_a_row_is_at_work_the_line_has_no_words_and_the_frame_says_that_it_is_quiet() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let working = by_a_row("Reading src/a.rs");
    for ms in [0, 100, 300, 1000, 20_000] {
        let laid = live.lay(Some(&working), at(t0, ms), true);
        assert!(laid.line.is_none(), "the row says what the agent does, and the line says nothing at {ms} ms");
        assert!(laid.quiet, "and the frame is told that it is quiet by a row at {ms} ms: {laid:?}");
    }
}

#[test]
fn a_thread_that_does_not_say_the_work_by_a_row_has_a_line_that_is_not_quiet() {
    let (mut live, t0) = (Live::default(), Instant::now());
    live.lay(Some(&in_the_gap()), t0, true);
    let laid = live.lay(Some(&in_the_gap()), at(t0, 300), true);
    assert!(laid.line.is_some() && !laid.quiet, "no row is at work: the line speaks as it always did: {laid:?}");
}

#[test]
fn it_keeps_the_room_that_the_line_would_have_taken_from_the_first_frame_of_the_turn() {
    // MENDED to the new fact: the room used to begin at the moment the line would have come (300 ms in); it is the turn's own now and is there from its first frame, whether a row says
    // the work or not. The frame of that moment is still asked for, for the notices that a quiet line makes are due from it.
    let (mut live, t0) = (Live::default(), Instant::now());
    let working = by_a_row("Running cargo test");
    for ms in [0, 100, 299] {
        let laid = live.lay(Some(&working), at(t0, ms), true);
        assert_eq!(laid.room, ROOM, "the room is there at {ms} ms, before the line would have come");
        assert!(laid.frames, "and the frame of the moment in which the line would have come is asked for ({ms} ms)");
    }
    live.lay(Some(&working), at(t0, 300), true);
    assert_eq!(live.lay(Some(&working), at(t0, 2000), true).room, ROOM, "the room is the box of the line, and the end of the Thread is where it was with the line");
    assert!(!live.lay(Some(&working), at(t0, 3000), true).frames, "a quiet line at rest asks for no frame");
}

#[test]
fn the_room_stays_through_every_change_of_hands_between_a_row_and_the_line() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let mut rooms = Vec::new();
    for ms in (0..4000).step_by(50) {
        // A call for a second, a gap of half a second in which the line comes, a call again, a gap, a call.
        let facts = match ms {
            0..1000 | 1500..2500 | 3000..4000 => by_a_row("Running cargo test"),
            _ => in_the_gap(),
        };
        rooms.push((ms, live.lay(Some(&facts), at(t0, ms), true).room));
    }
    let first = rooms.iter().position(|(_, room)| *room == ROOM).expect("the room comes");
    assert!(rooms[first..].iter().all(|(_, room)| *room == ROOM), "once there, the room never gives way: {rooms:?}");
    assert!(rooms[..first].iter().all(|(_, room)| *room < ROOM));
}

#[test]
fn the_line_speaks_in_the_gap_between_two_calls_when_the_gap_has_stood_for_three_hundred_milliseconds() {
    let (mut live, t0) = (Live::default(), Instant::now());
    live.lay(Some(&by_a_row("Running cargo test")), t0, true);
    live.lay(Some(&by_a_row("Running cargo test")), at(t0, 1000), true);
    // The call ends and nothing is at work in a row: the line does not blink in at once, for a call that follows in a moment is no gap.
    assert!(live.lay(Some(&in_the_gap()), at(t0, 1100), true).line.is_none(), "not at once");
    assert!(live.lay(Some(&in_the_gap()), at(t0, 1399), true).line.is_none(), "not yet at 299 ms");
    let shown = live.lay(Some(&in_the_gap()), at(t0, 1400), true).line.expect("the gap has stood for 300 ms");
    assert_eq!((shown.line.verb.as_str(), shown.line.rest.as_str(), shown.alpha), ("Planning", "next moves", 0.0), "it says what the turn knows in the gap, and fades in");
    // The next call begins: a row has the work and the line goes in that very frame, with no fade out.
    let laid = live.lay(Some(&by_a_row("Reading src/a.rs")), at(t0, 2000), true);
    assert!(laid.line.is_none() && laid.quiet, "{laid:?}");
    // And it waits its 300 ms again when that call ends.
    assert!(live.lay(Some(&in_the_gap()), at(t0, 2500), true).line.is_none());
    assert!(live.lay(Some(&in_the_gap()), at(t0, 2799), true).line.is_none());
    assert!(live.lay(Some(&in_the_gap()), at(t0, 2800), true).line.is_some());
}

#[test]
fn a_gap_that_is_over_in_a_blink_does_not_make_the_line_blink() {
    let (mut live, t0) = (Live::default(), Instant::now());
    for (ms, facts) in [(0, by_a_row("Reading a.rs")), (1000, in_the_gap()), (1100, in_the_gap()), (1200, by_a_row("Reading b.rs")), (1300, by_a_row("Reading b.rs")), (1600, by_a_row("Reading b.rs"))] {
        assert!(live.lay(Some(&facts), at(t0, ms), true).line.is_none(), "no line at {ms} ms: no gap stood for 300 ms");
    }
}

#[test]
fn a_notice_that_no_row_can_say_is_still_the_lines_to_say() {
    // A thought is at work (the line has no verb to repeat) and the agent has told nothing for a minute: the silence is no row's words.
    let (mut live, t0) = (Live::default(), Instant::now());
    let silent = Facts { news: 1, ..by_a_row_with_no_words() };
    live.lay(Some(&silent), t0, true);
    assert!(live.lay(Some(&silent), at(t0, 30_000), true).line.is_none(), "a half minute of work in a thought is said by the thought");
    let shown = live.lay(Some(&silent), at(t0, 61_000), true).line.expect("the silence of a minute is the line's, in the frame in which it is due: a notice waits for no 300 ms");
    assert!(shown.line.quiet.is_some(), "it says that there is no word from the agent: {shown:?}");
    // The agent tells something: the notice goes and the thought's own shimmer says the work again.
    let heard = Facts { news: 2, ..silent.clone() };
    let laid = live.lay(Some(&heard), at(t0, 62_000), true);
    assert!(laid.line.is_none() && laid.quiet, "{laid:?}");
}

fn by_a_row_with_no_words() -> Facts {
    Facts::default().carried(true)
}

#[test]
fn a_wait_for_an_answer_and_a_stop_that_was_not_heard_are_the_lines_to_say() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let waits = Facts { waits: true, news: 1, ..by_a_row_with_no_words() };
    live.lay(Some(&waits), t0, true);
    assert!(live.lay(Some(&waits), at(t0, 19_999), true).line.is_none(), "a thought that waits is the thought's own until 20 s");
    let shown = live.lay(Some(&waits), at(t0, 20_000), true).line.expect("after 20 s a thought that waits for the person is said, in the frame in which it is due");
    assert!(shown.line.waits.is_some(), "{shown:?}");
    let (mut live, t0) = (Live::default(), Instant::now());
    let stuck = Facts { not_stopped: true, ..by_a_row("Running cargo test") };
    live.lay(Some(&stuck), t0, true);
    let shown = live.lay(Some(&stuck), at(t0, 300), true).line.expect("a Stop that the agent has not heard is said whatever the row says");
    assert!(shown.line.not_stopped.is_some(), "{shown:?}");
}

#[test]
fn a_turn_that_is_sent_again_is_the_lines_to_say_in_the_frame_that_it_is_told() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let working = by_a_row("Reading src/a.rs");
    let wait = Retrying { attempt: 1, of: 3, left: Some(8) };
    let shown = live.lay_with(Some(&working), Some(wait), t0, true).line.expect("a retry is told as it is, with no wait");
    assert_eq!(shown.line.verb, "Retrying");
}

#[test]
fn a_run_of_pictures_has_the_room_in_its_first_frame_and_no_words() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let steady = Facts { steady: true, ..by_a_row("Reading src/a.rs") };
    let laid = live.lay(Some(&steady), t0, false);
    assert!(laid.line.is_none() && laid.quiet, "{laid:?}");
    assert_eq!(laid.room, ROOM, "what a picture shows must not depend on how long a script took: the room is there from the first frame");
    assert!(!laid.frames, "and nothing is waited for");
}

#[test]
fn a_line_that_goes_with_the_turn_forgets_that_a_row_said_the_work() {
    let (mut live, t0) = (Live::default(), Instant::now());
    live.lay(Some(&by_a_row("Reading src/a.rs")), t0, true);
    live.lay(Some(&by_a_row("Reading src/a.rs")), at(t0, 500), true);
    let over = live.lay(None, at(t0, 600), true);
    assert!(over.line.is_none() && !over.quiet, "no line and no quiet line when the turn is over (the room falls over its own time): {over:?}");
    live.lay(Some(&in_the_gap()), at(t0, 700), true);
    assert!(live.lay(Some(&in_the_gap()), at(t0, 999), true).line.is_none(), "the next turn's line waits its own 300 ms");
    assert!(live.lay(Some(&in_the_gap()), at(t0, 1000), true).line.is_some());
}
