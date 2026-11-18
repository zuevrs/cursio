//! The notice of a quiet agent has the Stop beside it, in a window (`fix182_threads_real_runs`, t1, b721): from the minute that the line says
//! `no word from OpenCode for 1m` there is a Stop in the same line, which says Stop to the agent once, as the Stop of the pill does; before the
//! minute and after the next word there is none, and in a narrow pane the line is still one line. The line as data is
//! `tests/live_line_stop.rs`. No agent runs: the Thread is told by hand, and the time is the window's motion clock.

use super::*;
use crate::chat::Event;
use std::collections::BTreeMap;

type Placed = (f32, f32, f32, f32);
type Boxes = BTreeMap<String, Placed>;

/// A message that has just been sent to an agent that has said nothing.
fn at_send() -> Vec<Event> {
    vec![Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }]
}

/// The window drawn a few frames at `width` by `height`, and the boxes that are named in the last of them.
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

/// What the window is told, and one frame drawn after it, with nothing forgotten.
fn hear(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// One second of an agent at work that tells the window only the clock of the turn and a heartbeat.
fn beat_for_a_second(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, secs: u64) -> Boxes {
    crate::widgets::advance_clock(Duration::from_millis(1000));
    hear(cx, handle, terminal, view, vec![Event::Beat, Event::Working { doing: None, secs }])
}

fn lies_in(inner: Placed, outer: Placed) -> bool {
    inner.0 >= outer.0 - 1.0 && inner.0 + inner.2 <= outer.0 + outer.2 + 1.0 && inner.1 >= outer.1 - 1.0 && inner.1 + inner.3 <= outer.1 + outer.3 + 1.0
}

fn names(boxes: &Boxes) -> Vec<&str> {
    boxes.keys().map(String::as_str).filter(|name| name.starts_with("chat-live")).collect()
}

#[gpui_kit::test]
fn from_the_minute_of_silence_the_stop_stands_beside_the_words_and_a_press_says_stop_once(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 860.0, 900.0);
    crate::widgets::advance_clock(Duration::from_millis(300));
    drawn(cx, handle, &view, 860.0, 900.0);
    for secs in 1..=59u64 {
        let boxes = beat_for_a_second(cx, handle, &terminal, &view, secs);
        assert!(!boxes.contains_key("chat-live-stop") && !boxes.contains_key("chat-live-quiet"), "{secs} s: no words and no Stop yet: {:?}", names(&boxes));
    }
    let boxes = beat_for_a_second(cx, handle, &terminal, &view, 60);
    assert!(boxes.contains_key("chat-live-quiet"), "the words come at the minute: {:?}", names(&boxes));
    let (line, stop, words) = (boxes["chat-live-line"], boxes["chat-live-stop"], boxes["chat-live-quiet"]);
    assert!(lies_in(stop, line), "the Stop is inside the line: {stop:?} in {line:?}");
    assert!(stop.0 >= words.0 + words.2 - 1.0, "and stands after the words: {stop:?} after {words:?}");
    assert!(line.3 <= 28.0, "one line still: {line:?}");
    let said = cx
        .update_window(handle, |_, window, cx| {
            forget_told();
            click_on(window, cx, "chat-live-stop");
            window.render_frame(cx);
            said_so()
        })
        .unwrap();
    assert_eq!(said, vec![chat::Input::Cancel], "one Stop, the one that the pill's button says");
    // The next word of the agent takes both away in its frame.
    let told = hear(cx, handle, &terminal, &view, vec![Event::Usage { used: 1000, size: 200_000, cost: None }]);
    assert!(!told.contains_key("chat-live-stop") && !told.contains_key("chat-live-quiet"), "{:?}", names(&told));
}

#[gpui_kit::test]
fn in_a_narrow_pane_the_words_give_way_to_the_stop_and_the_line_stays_one_line(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 300.0, 700.0);
    crate::widgets::advance_clock(Duration::from_millis(300));
    drawn(cx, handle, &view, 300.0, 700.0);
    for secs in 1..=70u64 {
        beat_for_a_second(cx, handle, &terminal, &view, secs);
    }
    let boxes = drawn(cx, handle, &view, 300.0, 700.0);
    let (line, stop, words) = (boxes["chat-live-line"], boxes["chat-live-stop"], boxes["chat-live-quiet"]);
    assert!(lies_in(stop, line), "the Stop is whole inside the line at 300 points: {stop:?} in {line:?}");
    // MENDED to the new fact (b2492, his A987a): one line of the 14-point words is 22 high (it was 17 in 12.5); two would be 44.
    assert!(line.3 <= 28.0 && words.3 <= 24.0, "one line, the words cut and not wrapped: {line:?} {words:?}");
    assert!(words.0 + words.2 <= stop.0 + 1.0, "the words end before the Stop begins: {words:?} then {stop:?}");
}
