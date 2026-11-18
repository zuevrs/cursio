//! The room of the line of a turn at work stands (b2503). The line keeps `ROOM` points under the last row; it comes with the line, `COME_AFTER` after the first frame of the
//! stretch of work, eases in over `Tempo::LEAVE` and then stays, whoever says the work (a row or the line), whatever the line says and however many calls come and go, until the
//! turn ends, when it falls once. A turn that is over before the line would have come never had it. The tests name the CONSTANT: the room of a line that is a row taller
//! (`build_working_turn_cursor_look_b`) is a new `ROOM`, not a new test. `tests::live_line` and `tests::say_it_once` pin the same room in the places where it was first told;
//! `window_tests::live_line_room` draws it.

use crate::chat_ui::live_line::{COME_AFTER, Facts, Live, ROOM};
use crate::widgets::Tempo;
use std::time::{Duration, Instant};

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

/// What a turn of nine seconds tells the line, as the facts of each frame: a first second in which no row says the work, a call that a row says, a gap in which the line speaks, a call
/// again, the agent's own words, and a last call. Then the turn is over and the Thread has no facts.
fn through_a_turn(ms: u64) -> Option<Facts> {
    let secs = ms / 1000;
    let by_a_row = |doing: &str| Facts { doing: Some(doing.to_string()), secs, ..Facts::default() }.carried(true);
    let by_the_line = |doing: Option<&str>| Facts { doing: doing.map(str::to_string), secs, ..Facts::default() };
    match ms {
        0..1000 => Some(by_the_line(None)),
        1000..3000 => Some(by_a_row("Reading src/a.rs")),
        3000..4000 => Some(by_the_line(Some("Planning next moves"))),
        4000..7000 => Some(by_a_row("Running cargo test")),
        7000..8000 => Some(by_the_line(Some("Writing"))),
        8000..9000 => Some(by_a_row("Editing src/b.rs")),
        _ => None,
    }
}

#[test]
fn the_room_is_the_constant_from_the_frame_in_which_it_has_come_to_the_frame_in_which_the_turn_ends() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let rooms: Vec<(u64, f32)> = (0..10_000).step_by(16).map(|ms| (ms, live.lay(through_a_turn(ms).as_ref(), at(t0, ms), true).room)).collect();
    let came = rooms.iter().position(|(_, room)| *room > 0.0).expect("the room comes with the line");
    assert!(rooms[..came].iter().all(|(ms, room)| *room == 0.0 && *ms < COME_AFTER.as_millis() as u64 + 16), "none before the line would have come: {:?}", &rooms[..=came]);
    let whole = rooms.iter().position(|(_, room)| *room == ROOM).expect("the room is the whole of ROOM");
    let ease = Tempo::LEAVE.time.as_millis() as u64;
    assert!(rooms[whole].0 - rooms[came - 1].0 <= ease + 16, "it eases in over the room's own time and no longer: {:?}", &rooms[came - 1..=whole]);
    let over = rooms.iter().position(|(ms, _)| *ms >= 9000).expect("the turn ends");
    assert!(rooms[whole..over].iter().all(|(_, room)| *room == ROOM), "from the frame in which it is whole to the last frame of the turn it is ROOM, whoever says the work: {:?}", &rooms[whole..over]);
    let after = &rooms[over - 1..];
    assert!(after.windows(2).all(|pair| pair[1].1 <= pair[0].1), "it falls once and does not come back: {after:?}");
    assert_eq!(rooms.last().map(|(_, room)| *room), Some(0.0), "and it is gone");
    assert!(after.iter().take_while(|(_, room)| *room > 0.0).count() as u64 * 16 <= ease + 32, "within the room's own time: {after:?}");
}

#[test]
fn a_turn_that_is_over_before_the_line_would_have_come_never_had_a_room_and_moved_nothing() {
    for over in [16, 100, 299] {
        let (mut live, t0) = (Live::default(), Instant::now());
        let facts = Facts { doing: Some("Reading src/a.rs".to_string()), ..Facts::default() };
        let mut rooms = Vec::new();
        for ms in (0..1000).step_by(8) {
            rooms.push(live.lay((ms < over).then_some(&facts), at(t0, ms), true).room);
        }
        assert!(rooms.iter().all(|room| *room == 0.0), "a turn of {over} ms: the end of the Thread was never lifted for a line that never came: {rooms:?}");
    }
}

#[test]
fn the_next_turn_has_its_room_from_its_own_line_and_the_one_before_it_has_gone() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let said = Facts::default();
    live.lay(Some(&said), t0, true);
    live.lay(Some(&said), at(t0, 400), true);
    assert_eq!(live.lay(Some(&said), at(t0, 1000), true).room, ROOM);
    live.lay(None, at(t0, 1100), true);
    assert_eq!(live.lay(None, at(t0, 2000), true).room, 0.0, "the first turn's room is gone");
    // The second turn begins: its first 300 ms have no room, as the first turn's had none.
    assert_eq!(live.lay(Some(&said), at(t0, 2100), true).room, 0.0);
    assert_eq!(live.lay(Some(&said), at(t0, 2300), true).room, 0.0, "not yet at 200 ms of the second turn");
    live.lay(Some(&said), at(t0, 2400), true);
    assert_eq!(live.lay(Some(&said), at(t0, 3400), true).room, ROOM, "and it has its room once its line has come");
}
