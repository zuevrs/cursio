//! A Thread that began anew says that its agent is starting, in the line that every other start has (b50). The pane of such a Thread was a
//! Terminal that was switched to a Thread and found no session to go back to (`Terminal::begins_anew`): it has its field at the foot from its
//! first frame (`chat_states::field_wants_middle`), so the empty room, which draws `Starting NAME...` under a field that stands in the middle,
//! draws nothing, and the pill over the field, which needs a row in the log, did not either: until the agent was up the Thread said nothing
//! at all. The pill says it now, with the same words and the same spinner as the pill of any other agent, and never beside the room's own
//! line. Each test is one way of beginning, told to the window as the program of the pane tells it (no agent runs), and every frame of it is
//! written down by `omp_field_stays`, whose helpers these are.

use super::omp_field_stays::{Begins, Frame, at_the_foot, hello, omp_window, play, timeline};
use super::*;
use crate::chat_ui::live_line::START_AFTER;
use crate::widgets;

/// The moment, in the script of `omp_field_stays::start`, at which the agent says that it is up. Mended by build240: it is after the time
/// that the line of a start waits (`START_AFTER`; it was 1000 ms when the line came at 300), so that the line has a time to stand in; and by fix478 (his A998d):
/// 8000 ms, two seconds after the six that the line waits now (it was 4000, two seconds after the two).
const UP: u64 = 8000;

/// How long after the first frame of a start its line comes (`live_line::START_AFTER`: six seconds, fix478, his A998d; two, build240, his A709; it was 300 ms).
const COME_AFTER: u64 = START_AFTER.as_millis() as u64;

/// The names of what the room and the pill drew in a frame: the lines that say what the agent is doing, and the state that the room is in.
fn drawn(frame: &Frame) -> Vec<&str> {
    frame.line.rsplit("drawn [").next().unwrap_or_default().trim_end_matches(']').split_whitespace().collect()
}

/// The first frames of a start and then the agent up, with nothing else told: `moments` are the milliseconds, and the last of them has the
/// agent's hello.
fn up_at(who: &str, moments: &[u64]) -> Vec<(u64, Vec<Event>)> {
    let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s-1".into()) };
    moments.iter().map(|&at| (at, if at == UP { vec![hello.clone()] } else { Vec::new() })).collect()
}

#[gpui_kit::test]
fn a_thread_of_omp_that_began_anew_draws_the_line_of_the_start_until_the_agent_is_up(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Anew, vec![Event::Reset, hello(false, None)]);
    let frames = play(cx, handle, &terminal, &view, up_at("omp", &[0, 300, 600, 1000, 3000, 5999, 6000, 6030, 7000, 8000, 8030, 8300, 10000, 13000]));
    // The pill is the line, from the first frame to the one before the agent is up, and then it is the room that it always had.
    // Mended by build81 b3: the pill is the line of the start and it comes after the first frame like the line of every other start. Mended again by
    // build240 (his A709): it is not 300 ms but two seconds (`live_line::START_AFTER`), and by fix478 (his A998d) six: nothing for the first six seconds, then the
    // pill says it up to the frame before the agent is up.
    for frame in &frames {
        let want: &[&str] = if frame.at < COME_AFTER { &[] } else if frame.at < UP { &["chat-edge"] } else { &["chat-state-anew"] };
        assert_eq!(drawn(frame), want, "at {} ms:\n{}", frame.at, timeline(&frames));
    }
    // The line is no reason for the field to move: it is at the foot in every frame, where it first stood.
    at_the_foot(&frames, "a Thread that began anew, with the line of its start");
}

#[gpui_kit::test]
fn a_thread_of_any_other_agent_that_began_anew_says_it_in_the_same_way(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    for who in ["Claude Code", "Codex", "pi"] {
        let first = Event::Hello { who: who.into(), cwd: "/w".into(), ready: false, session: None };
        let (_guard, handle, terminal, view) = omp_window(cx, Begins::Anew, vec![Event::Reset, first]);
        let frames = play(cx, handle, &terminal, &view, up_at(who, &[0, 400, 3000, 5999, 6000, 7000, 8000, 8400]));
        for frame in &frames {
            // Mended by build81 b3: nothing before the line has come, the pill after it (see the test above; build240: two seconds, not 300 ms; fix478: six).
            let want: &[&str] = if frame.at < COME_AFTER { &[] } else if frame.at < UP { &["chat-edge"] } else { &["chat-state-anew"] };
            assert_eq!(drawn(frame), want, "{who}, at {} ms:\n{}", frame.at, timeline(&frames));
        }
    }
}

#[gpui_kit::test]
fn a_new_thread_keeps_the_line_of_its_room_and_draws_no_second_one(cx: &mut TestAppContext) {
    // A Thread that did not begin anew has its field in the middle while the agent starts, and the room says it there. The pill does not say it
    // again over the field: one line, as before.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::New, vec![Event::Reset, hello(false, None)]);
    let frames = play(cx, handle, &terminal, &view, up_at("omp", &[0, 300, 600, 1000, 3000, 5999, 6000, 6030, 7000, 8000, 8030, 8300, 10000, 13000]));
    for frame in &frames {
        // Mended by build81 b3: the room's line comes after the first frame as well (one rule for every line of a start; build240: two seconds; fix478: six).
        let want: &[&str] = if frame.at < COME_AFTER || frame.at >= UP { &[] } else { &["chat-starting"] };
        assert_eq!(drawn(frame), want, "at {} ms:\n{}", frame.at, timeline(&frames));
    }
}

#[gpui_kit::test]
fn a_thread_that_was_asked_to_go_back_to_a_session_is_said_to_be_loading_by_its_card_and_by_no_line_of_the_start(cx: &mut TestAppContext) {
    // The card of a Thread that goes back to a session covers the room and says what is going on: a line of the start under it would be a
    // second thing said of the same wait.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, None)]);
    // Build240 and fix478: the frames run past the six seconds that a line of a start waits, so that a line which came then would show beside the card.
    let frames = play(cx, handle, &terminal, &view, up_at("omp", &[0, 300, 600, 1000, 2000, 2500, 3000, 4000, 6000, 6500, 7000, 8000]));
    for frame in frames.iter().filter(|frame| frame.at < UP) {
        let names = drawn(frame);
        assert!(names.iter().any(|name| name.starts_with("chat-state-")), "at {} ms the card says it:\n{}", frame.at, timeline(&frames));
        assert!(!names.contains(&"chat-edge") && !names.contains(&"chat-starting"), "at {} ms no line of the start beside it:\n{}", frame.at, timeline(&frames));
    }
}
