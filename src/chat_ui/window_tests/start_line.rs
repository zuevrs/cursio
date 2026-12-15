//! The quiet line that says the agent is on its way up, in a window (build81_thread_ready_start, `b3`; the owner's answer A471): over a Thread that has
//! rows it stands under the last row in the room of the working line, it comes six seconds after the start began and not before (fix478, his A998d: it was
//! two seconds from build240, his A709, and 300 ms before that), it is no row of the list, it goes in the very frame in which the agent says that it is up, and it is not said beside the Thread's own
//! note of a wake. What it says in each moment, as data, is in `tests/start_line.rs`. No agent runs: the Thread is told by hand, and the time is the
//! window's motion clock, pinned and moved by the test. The line of an agent whose start takes about a minute (dsh, Hermes Agent) comes with the first second and counts its
//! seconds as a turn's line does: the last two tests.

use super::edit_and_revert::Boxes;
use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::live_line::START_AFTER;
use std::time::Duration;

const WHO: &str = "Claude Code";

fn message(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

/// A Thread that is begun again over what it had said (a switch of the agent, a Thread that goes back to a session): the agent is not up and the
/// conversation has rows.
fn with_rows_and_no_agent() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: WHO.into(), cwd: "/w".into(), ready: false, session: None },
        message("an earlier question"),
        Event::Started,
        Event::Said { text: "an earlier answer".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The same with one row only, which is the last: where the line stands is read from it.
fn with_one_row_and_no_agent() -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: WHO.into(), cwd: "/w".into(), ready: false, session: None }, message("an earlier question")]
}

fn up() -> Event {
    Event::Hello { who: WHO.into(), cwd: "/w".into(), ready: true, session: Some("s-1".into()) }
}

/// The window drawn a few frames at `width` by `height`, at the time that it is, and the boxes that are named in the last of them.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32, height: f32) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        }
        crate::probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// What the window is told, and one frame drawn after it, with nothing forgotten: what the frame names is what that one frame drew.
fn hear(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// Time goes by on the window's motion clock, which the line reads.
fn pass(ms: u64) {
    crate::widgets::advance_clock(Duration::from_millis(ms));
}

fn names(boxes: &Boxes) -> Vec<&str> {
    boxes.keys().map(String::as_str).filter(|name| name.starts_with("chat-live") || name.starts_with("chat-edge") || name.starts_with("chat-starting")).collect()
}

/// The name that says what the line says, if there is a line.
fn says(boxes: &Boxes) -> Option<&str> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-live-says-"))
}

#[gpui_kit::test]
fn the_line_is_not_there_at_the_first_frame_and_comes_six_seconds_after_it_under_the_last_row(cx: &mut TestAppContext) {
    // Mended by build240 (his A709) and again by fix478 (his A998d): the line of a start comes `START_AFTER` (six seconds) after the start began; it came at two
    // seconds, and before that at 300 ms.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, with_one_row_and_no_agent());
    let first = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(!first.keys().any(|name| name.starts_with("chat-live")), "an agent that is up in less than six seconds shows nothing: {:?}", names(&first));
    pass(300);
    assert!(!drawn(cx, handle, &view, 860.0, 900.0).contains_key("chat-live-line"), "not at 300 ms, where it used to come");
    pass(START_AFTER.as_millis() as u64 - 301);
    assert!(!drawn(cx, handle, &view, 860.0, 900.0).contains_key("chat-live-line"), "not yet a millisecond before the six seconds");
    pass(1);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    let line = boxes["chat-live-line"];
    let last = boxes["msg-box-0"];
    assert!(says(&boxes).is_some_and(|words| words.starts_with("starting-claude-code")), "it says that the agent starts: {:?}", names(&boxes));
    // MENDED to the new fact (b2492, his A987a): the air over the line is `AIR` (12) where it was 4, so the slack of this pin (the air and 8 points) goes up with it: it was 0 to 12.
    let air = line.1 - (last.1 + last.3);
    assert!((0.0..=crate::chat_ui::live_line::AIR + 8.0).contains(&air), "the line is just under the last row, {air} points: {line:?} under {last:?}");
    assert!(line.3 <= 28.0, "one line, not a box of lines: {line:?}");
    assert!(!boxes.contains_key("chat-edge"), "the pill does not say it again over a Thread that has rows: {:?}", names(&boxes));
    assert!(!boxes.contains_key("chat-starting"), "nor does the room, which is for an empty Thread: {:?}", names(&boxes));
}

#[gpui_kit::test]
fn the_line_goes_in_the_very_frame_in_which_the_agent_is_up(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, with_rows_and_no_agent());
    drawn(cx, handle, &view, 860.0, 900.0);
    // Mended by fix478 (his A998d): the line comes at six seconds (`START_AFTER`), so it is looked at half a second after (it was 2.5 s).
    pass(START_AFTER.as_millis() as u64 + 500);
    assert!(drawn(cx, handle, &view, 860.0, 900.0).contains_key("chat-live-line"), "it was there");
    let over = hear(cx, handle, &terminal, &view, vec![up()]);
    assert!(!over.keys().any(|name| name.starts_with("chat-live")), "and it went in the frame that heard the hello: {:?}", names(&over));
    pass(5000);
    let rest = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(!rest.keys().any(|name| name.starts_with("chat-live")), "and a Thread at rest has none: {:?}", names(&rest));
}

#[gpui_kit::test]
fn an_agent_that_is_up_before_the_line_has_come_shows_no_line_at_all(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, with_rows_and_no_agent());
    drawn(cx, handle, &view, 860.0, 900.0);
    // Mended by build240: 1500 ms (it was 200): an agent that is up within the quiet has no line to tell about. Mended by fix478 (his A998d): 5500 ms, near the end of
    // the six seconds, and the frames after the hello go past them: an agent that is up in time never shows the line, however late the frame.
    pass(5500);
    assert!(!drawn(cx, handle, &view, 860.0, 900.0).keys().any(|name| name.starts_with("chat-live")));
    hear(cx, handle, &terminal, &view, vec![up()]);
    for ms in [100, 300, 1000] {
        pass(ms);
        let boxes = drawn(cx, handle, &view, 860.0, 900.0);
        assert!(!boxes.keys().any(|name| name.starts_with("chat-live")), "no line at {ms} ms after the hello: {:?}", names(&boxes));
    }
}

#[gpui_kit::test]
fn the_line_is_no_row_of_the_list_and_the_conversation_does_not_know_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, with_rows_and_no_agent());
    drawn(cx, handle, &view, 860.0, 900.0);
    let rows = cx.update(|cx| view.read(cx).rows.len());
    let items = cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len()));
    // Mended by fix478 (his A998d): the line comes at six seconds, so it is looked at a tenth of a second after (it was 2.1 s).
    pass(START_AFTER.as_millis() as u64 + 100);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(boxes.contains_key("chat-live-line"), "the line is there: {:?}", names(&boxes));
    assert_eq!(cx.update(|cx| view.read(cx).rows.len()), rows, "the list has no row for it, so the find and the selection do not know it");
    assert_eq!(cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len())), items, "and the conversation has no item for it");
}

#[gpui_kit::test]
fn the_field_takes_a_message_under_the_line_and_the_message_waits_in_the_strip_in_the_same_frames(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, with_rows_and_no_agent());
    forget_told();
    drawn(cx, handle, &view, 860.0, 900.0);
    // Mended by fix478 (his A998d): the line is up when the message is said, which is after the six seconds now (it was 2.1 s). A message said inside the quiet is
    // `first_words_window`'s: the line comes 300 ms after its words.
    pass(START_AFTER.as_millis() as u64 + 100);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("while you start", window, cx));
            view.empty = false;
            view.send(window, cx);
        });
    })
    .unwrap();
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(boxes.contains_key("chat-live-line"), "the line stays: {:?}", names(&boxes));
    assert!(boxes.contains_key("chat-foot-chip-queue"), "and the message stands in the queue over the field, as the chip of it");
    assert!(said_so().is_empty(), "it was told to no one");
}

#[gpui_kit::test]
fn a_thread_that_is_woken_says_it_in_its_own_note_and_the_line_of_the_start_does_not_say_it_twice(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut told = vec![message("hi"), Event::Started, Event::Said { text: "hello".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }];
    told.extend([Event::Asleep { on: true }, Event::Asleep { on: false }, Event::Hello { who: WHO.into(), cwd: "/w".into(), ready: false, session: Some("s-1".into()) }]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    drawn(cx, handle, &view, 860.0, 900.0);
    for ms in [400, 1000, 5000] {
        pass(ms);
        let boxes = drawn(cx, handle, &view, 860.0, 900.0);
        assert!(!boxes.keys().any(|name| name.starts_with("chat-live")), "a wake is said by its note and not by the line, at {ms} ms: {:?}", names(&boxes));
    }
}

#[gpui_kit::test]
fn a_thread_that_is_woken_keeps_the_pill_that_it_always_had_over_its_field(cx: &mut TestAppContext) {
    // The first build of the pack took the pill away from a wake (the card of the load covers the note, and nothing said that the agent was on its way:
    // the golden picture `golden_chat_asleep_waking` showed it); the pill stays where the line of the start does not stand.
    let _clock = crate::widgets::step_clock_in_test();
    let mut told = vec![message("hi"), Event::Started, Event::Said { text: "hello".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }];
    told.extend([Event::Asleep { on: true }, Event::Asleep { on: false }, Event::Hello { who: WHO.into(), cwd: "/w".into(), ready: false, session: Some("s-1".into()) }]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(boxes.contains_key("chat-edge"), "the pill says that the agent is on its way, as it did before the pack: {:?}", names(&boxes));
    assert!(!boxes.keys().any(|name| name.starts_with("chat-live")), "and the line of the start is not there too: {:?}", names(&boxes));
}

#[gpui_kit::test]
fn the_pill_of_a_thread_that_is_woken_has_the_door_of_a_start_at_the_second_that_the_line_of_a_start_has_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut told = vec![message("hi"), Event::Started, Event::Said { text: "hello".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }];
    told.extend([Event::Asleep { on: true }, Event::Asleep { on: false }, Event::Hello { who: WHO.into(), cwd: "/w".into(), ready: false, session: Some("s-1".into()) }]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    let door = crate::wait_ladder::DOOR_AT.as_millis() as u64;
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(door - 1);
    let before = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(before.contains_key("chat-edge") && !before.contains_key("chat-start-pill-stop"), "no way out a moment before the second: {:?}", names(&before));
    pass(1);
    let after = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(after.contains_key("chat-start-pill-stop"), "the way out stands from the second: {:?}", names(&after));
    forget_told();
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-start-pill-stop")).unwrap();
    assert_eq!(said_so(), [crate::chat::Input::StopWaiting], "the press tells the engine to stop waiting for the start");
}

#[gpui_kit::test]
fn the_doors_of_that_pill_are_whole_in_it_or_left_out_and_the_stop_stays_in_a_narrow_pane_in_russian(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    let mut told = vec![message("hi"), Event::Started, Event::Said { text: "hello".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }];
    told.extend([Event::Asleep { on: true }, Event::Asleep { on: false }, Event::Hello { who: WHO.into(), cwd: "/w".into(), ready: false, session: Some("s-1".into()) }]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(crate::wait_ladder::DOOR_AT.as_millis() as u64 + 1);
    let right = |one: (f32, f32, f32, f32)| one.0 + one.2;
    let wide = drawn(cx, handle, &view, 860.0, 900.0);
    let pill = wide["chat-edge"];
    for door in ["chat-start-pill-stop", "chat-start-pill-terminal"] {
        assert!(wide.contains_key(door) && right(wide[door]) <= right(pill) + 0.5, "{door}: in a wide pane both doors are in the pill: {:?}", names(&wide));
    }
    for width in [600.0, 440.0, 380.0, 320.0] {
        let boxes = drawn(cx, handle, &view, width, 900.0);
        let pill = boxes["chat-edge"];
        let stop = boxes.get("chat-start-pill-stop").copied().unwrap_or_else(|| panic!("at {width} the Stop is drawn: {:?}", names(&boxes)));
        assert!(right(stop) <= right(pill) + 0.5 && stop.1 + stop.3 <= pill.1 + pill.3 + 0.5, "at {width} the Stop stands whole in the pill: {stop:?} {pill:?}");
        // The other door is whole in the pill, or it is left out and is not drawn at all.
        if let Some(screen) = boxes.get("chat-start-pill-terminal") {
            assert!(right(*screen) <= right(pill) + 0.5 && screen.1 + screen.3 <= pill.1 + pill.3 + 0.5, "at {width} the other door is not cut by the pill's edge: {screen:?} {pill:?}");
        }
    }
}

/// The seconds that the line counts, from the name of the box that holds them (`chat-live-time-4s`).
fn counted(boxes: &Boxes) -> Option<&str> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-live-time-"))
}

/// A switch to the agent `who`: the Thread has the rows of an earlier conversation and the agent is not up.
fn rows_and_agent_not_up(who: &str) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: who.into(), cwd: "/w".into(), ready: false, session: None },
        message("an earlier question"),
        Event::Started,
        Event::Said { text: "an earlier answer".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

#[gpui_kit::test]
fn the_line_of_a_start_that_takes_a_minute_counts_its_seconds_from_the_first_until_the_agent_is_up(cx: &mut TestAppContext) {
    // dsh and Hermes Agent take about a minute to start, and a switch to either with rows above has this line and no card of an empty Thread: the line comes with the first second and counts as the
    // line of a turn does, so that the minute is not a standstill.
    let _home = crate::testkit::vendors::dsh::TestHome::new("start-line-counts");
    for who in ["dsh", "Hermes Agent"] {
        let _clock = crate::widgets::step_clock_in_test();
        let (_guard, handle, terminal, view) = chat_window(cx, true, rows_and_agent_not_up(who));
        let first = drawn(cx, handle, &view, 860.0, 900.0);
        assert!(!first.keys().any(|name| name.starts_with("chat-live")), "{who}: nothing in the first frame: {:?}", names(&first));
        for secs in 1..=3u64 {
            pass(1000);
            let boxes = drawn(cx, handle, &view, 860.0, 900.0);
            assert!(boxes.contains_key("chat-live-line"), "{who}: the line is there from the first second ({secs} s): {:?}", names(&boxes));
            assert_eq!(counted(&boxes), Some(format!("{secs}s").as_str()), "{who}: it counts the seconds of the start: {:?}", names(&boxes));
        }
        pass(9_000);
        let twelve = drawn(cx, handle, &view, 860.0, 900.0);
        assert_eq!(counted(&twelve), Some("12s"), "{who}: and goes on by the second: {:?}", names(&twelve));
        let over = hear(cx, handle, &terminal, &view, vec![Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s-1".into()) }]);
        assert!(!over.keys().any(|name| name.starts_with("chat-live")), "{who}: the line and its count go in the frame in which the agent is up: {:?}", names(&over));
    }
}

#[gpui_kit::test]
fn the_line_of_any_other_start_has_its_words_and_no_seconds(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, rows_and_agent_not_up(WHO));
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(START_AFTER.as_millis() as u64 + 500);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(boxes.contains_key("chat-live-line"), "the line has come: {:?}", names(&boxes));
    assert_eq!(counted(&boxes), None, "an agent whose start is not a long one says what it does and counts nothing: {:?}", names(&boxes));
    pass(30_000);
    let late = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(counted(&late), None, "not later either: the seconds are those of a start that takes a minute: {:?}", names(&late));
}
