//! The room of the line of a turn at work stands (b2503). The line keeps `ROOM` points under the last row; the room is the turn's own and is there from the turn's first frame, not
//! from the line, which comes `COME_AFTER` later (MENDED to the new fact: the end of the Thread moves in that first frame for the message that began the turn, and the room moves
//! with it, so it never rises a second time under a reader for a line that is not drawn yet). It stays whoever says the work (a row or the line), whatever the line says and however
//! many calls come and go, until the turn ends, when it falls once over `Tempo::LEAVE` (on the card's own curve where a card that asks comes in that frame). The tests name the CONSTANT: the room of a line that is a row taller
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
fn the_room_is_the_constant_from_the_first_frame_of_the_turn_to_the_frame_in_which_it_ends() {
    // MENDED to the new fact: it used to come with the line, 300 ms in, and ease in over the room's own time; it is whole in the first frame now, and nothing comes later.
    let (mut live, t0) = (Live::default(), Instant::now());
    let rooms: Vec<(u64, f32)> = (0..10_000).step_by(16).map(|ms| (ms, live.lay(through_a_turn(ms).as_ref(), at(t0, ms), true).room)).collect();
    assert_eq!(rooms[0], (0, ROOM), "the first frame of the turn has the whole room, before the line, which comes at {} ms", COME_AFTER.as_millis());
    let ease = Tempo::LEAVE.time.as_millis() as u64;
    let over = rooms.iter().position(|(ms, _)| *ms >= 9000).expect("the turn ends");
    assert!(rooms[..over].iter().all(|(_, room)| *room == ROOM), "from the first frame to the last frame of the turn it is ROOM, whoever says the work: {:?}", &rooms[..over]);
    let after = &rooms[over - 1..];
    assert!(after.windows(2).all(|pair| pair[1].1 <= pair[0].1), "it falls once and does not come back: {after:?}");
    assert_eq!(rooms.last().map(|(_, room)| *room), Some(0.0), "and it is gone");
    assert!(after.iter().take_while(|(_, room)| *room > 0.0).count() as u64 * 16 <= ease + 32, "within the room's own time: {after:?}");
}

#[test]
fn a_turn_that_is_over_before_the_line_would_have_come_had_its_room_from_its_first_frame_and_gives_it_back_once() {
    // MENDED to the new fact: such a turn never had a room, because the room came with the line; it has the room of any turn now, from its first frame, and the end that rose
    // with the message that began the turn falls once when the turn is over.
    for over in [16, 100, 299] {
        let (mut live, t0) = (Live::default(), Instant::now());
        let facts = Facts { doing: Some("Reading src/a.rs".to_string()), ..Facts::default() };
        let mut rooms = Vec::new();
        for ms in (0..1000).step_by(8) {
            rooms.push(live.lay((ms < over).then_some(&facts), at(t0, ms), true).room);
        }
        assert_eq!(rooms[0], ROOM, "a turn of {over} ms: the room is there in its first frame: {rooms:?}");
        assert!(rooms.windows(2).all(|pair| pair[1] <= pair[0]), "a turn of {over} ms: the room falls once and never rises again: {rooms:?}");
        assert_eq!(rooms.last().copied(), Some(0.0), "a turn of {over} ms: and it is gone");
    }
}

#[test]
fn the_next_turn_has_its_room_from_its_own_first_frame_and_the_one_before_it_has_gone() {
    // MENDED to the new fact: the second turn's room used to come with its own line, after its first 300 ms; it is there in the second turn's first frame, as the first turn's was.
    let (mut live, t0) = (Live::default(), Instant::now());
    let said = Facts::default();
    assert_eq!(live.lay(Some(&said), t0, true).room, ROOM);
    live.lay(Some(&said), at(t0, 400), true);
    assert_eq!(live.lay(Some(&said), at(t0, 1000), true).room, ROOM);
    live.lay(None, at(t0, 1100), true);
    assert_eq!(live.lay(None, at(t0, 2000), true).room, 0.0, "the first turn's room is gone");
    assert_eq!(live.lay(Some(&said), at(t0, 2100), true).room, ROOM, "the second turn has its room in its first frame");
    assert_eq!(live.lay(Some(&said), at(t0, 2300), true).room, ROOM, "and keeps it while its line has not come");
    live.lay(Some(&said), at(t0, 2400), true);
    assert_eq!(live.lay(Some(&said), at(t0, 3400), true).room, ROOM, "and when its line has come");
}

#[test]
fn the_room_that_falls_when_the_turn_ends_begins_slowly_and_takes_no_more_than_a_fifth_of_itself_in_a_frame() {
    // The rows that it takes down are still going up with the last words of the answer: a fall that began with a third of the room in its first frame turned them in one frame (a row went up
    // by 3 points and down by 9 in the next). The fall has the room's own time; it is quick in the middle and begins and ends slowly.
    let (mut live, t0) = (Live::default(), Instant::now());
    let facts = Facts { doing: Some("Reading src/a.rs".to_string()), ..Facts::default() };
    assert_eq!(live.lay(Some(&facts), t0, true).room, ROOM);
    let rooms: Vec<f32> = (1..=20).map(|frame| live.lay(None, at(t0, 100 + 16 * frame), true).room).collect();
    let mut was = ROOM;
    let mut steps = Vec::new();
    for room in std::iter::once(ROOM).chain(rooms.iter().copied()) {
        steps.push(was - room);
        was = room;
    }
    assert!(steps.iter().all(|step| *step >= 0.0), "it only falls: {steps:?}");
    let first = steps.iter().copied().find(|step| *step > 0.0).expect("it falls");
    assert!(first <= ROOM / 20.0, "its first frame takes a twentieth of it at the most: {steps:?}");
    assert!(steps.iter().all(|step| *step <= ROOM / 5.0), "and no frame takes more than a fifth: {steps:?}");
    assert_eq!(rooms.last().copied(), Some(0.0), "and it is gone");
}

/// The room as the frames of 25 ms say it from the frame in which a card that asks came (`began`), a Thread that was at work before it: what a window draws (`ChatView::render`) asks of
/// the line in each frame, the card first.
fn rooms_while_a_card_comes(live: &mut Live, began: Instant) -> Vec<f32> {
    (0..=8)
        .map(|frame| {
            let now = at(began, 25 * frame);
            live.card_asks(true, now);
            live.lay_with(None, None, now, true).room
        })
        .collect()
}

#[test]
fn the_room_that_falls_in_the_frame_in_which_a_card_asks_goes_as_the_card_grows_and_no_row_goes_down() {
    // The card grows in from no height over `Tempo::LEAVE` (`ask_dock::room_comes`) and the rows go up by what it takes less what the room gives back. The room fell on the curve of a turn
    // that ends (slow at both ends) while the card grew on the curve of `Tempo::LEAVE` (quick at first): the rows of a tall pane went down by a point or two in the frames in which the room
    // went faster than the card (a card of 200 points: two frames of the eight). On one curve the rise of a frame is the card's less the room's, and the card is the taller.
    let leave = Tempo::LEAVE;
    let frame_ms = 25.0;
    for height in [60.0, 120.0, 200.0, 280.0, 400.0] {
        let (mut live, t0) = (Live::default(), Instant::now());
        let facts = Facts { doing: Some("Reading src/a.rs".to_string()), ..Facts::default() };
        assert_eq!(live.lay(Some(&facts), t0, true).room, ROOM);
        let rooms = rooms_while_a_card_comes(&mut live, at(t0, 100));
        let mut was = 0.0;
        for (frame, room) in rooms.iter().enumerate() {
            let done = (frame as f32 * frame_ms / leave.time.as_millis() as f32).min(1.0);
            assert!((room - ROOM * (1.0 - leave.curve.at(done))).abs() < 0.001, "the room is as much of the card's way as the card has gone: frame {frame}: {rooms:?}");
            let rose = height * leave.curve.at(done) - (ROOM - room);
            assert!(rose - was >= -0.001, "a card of {height} points: no row goes down in frame {frame}: {rooms:?}");
            was = rose;
        }
        assert_eq!(rooms.last().copied(), Some(0.0), "and the room is gone when the card has come");
    }
}

#[test]
fn the_room_that_is_kept_for_words_while_a_card_comes_falls_as_the_room_of_a_turn_that_ends_after_them() {
    // Only the room that falls in the frame in which the card came goes with it. Where the words of the answer are still waiting the room stays, the card grows without it, and the room that
    // goes after them goes as it does when no card asks: on a curve that goes with a card that has come already it would fall quick at first, in one frame by a third of itself.
    let (mut with_card, mut without, t0) = (Live::default(), Live::default(), Instant::now());
    let facts = Facts { doing: Some("Reading src/a.rs".to_string()), ..Facts::default() };
    for live in [&mut with_card, &mut without] {
        assert_eq!(live.lay(Some(&facts), t0, true).room, ROOM);
        live.hold_room_for_words(true);
    }
    for ms in (100..=400).step_by(25) {
        with_card.card_asks(true, at(t0, ms));
        assert_eq!(with_card.lay_with(None, None, at(t0, ms), true).room, ROOM, "the room is kept for the words at {ms} ms");
        assert_eq!(without.lay(None, at(t0, ms), true).room, ROOM, "and so it is without a card");
    }
    for live in [&mut with_card, &mut without] {
        live.hold_room_for_words(false);
    }
    let mut falls = Vec::new();
    for ms in (425..=700).step_by(25) {
        with_card.card_asks(true, at(t0, ms));
        let fell = with_card.lay_with(None, None, at(t0, ms), true).room;
        assert_eq!(fell, without.lay(None, at(t0, ms), true).room, "the room falls as it does with no card at {ms} ms");
        falls.push(fell);
    }
    assert_eq!(falls[0], ROOM, "the fall begins in the frame in which the words are let into view");
    assert!(ROOM - falls[1] <= ROOM / 5.0, "and begins slowly: {falls:?}");
}
