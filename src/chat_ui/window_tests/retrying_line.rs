//! The working line of a turn that is sent again by itself, in a window (`build53_retry_after_failure`): that it is there in the frame in which
//! the Thread is told of the wait, says `Retrying`, how long is left and which try it is, has a Stop inside it that stops the turn once, loses
//! the count and the Stop when the try has gone, and is gone when the agent goes on or the turn ends. What it says as data is in
//! `tests/retrying_words.rs`; what the engine does is in `acp/tests/retry_turns.rs`. No agent runs: the Thread is told by hand.

use super::*;
use crate::chat::{Event, How};
use std::collections::BTreeMap;

type Placed = (f32, f32, f32, f32);
type Boxes = BTreeMap<String, Placed>;

/// A message that has just been sent to an agent that has said nothing.
fn at_send() -> Vec<Event> {
    vec![Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }]
}

fn waits(attempt: u32, left: Option<u64>) -> Event {
    Event::Retrying { attempt, of: 3, left }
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

fn names(boxes: &Boxes) -> Vec<&str> {
    boxes.keys().map(String::as_str).filter(|name| name.starts_with("chat-live") || name.starts_with("chat-footer") || name.starts_with("msg-")).collect()
}

/// The name that says what the line says, if there is a line.
fn says(boxes: &Boxes) -> Option<&str> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-live-says-"))
}

/// The box of `inner` lies in the box of `outer`, with a point of slack.
fn lies_in(inner: Placed, outer: Placed) -> bool {
    inner.0 >= outer.0 - 1.0 && inner.0 + inner.2 <= outer.0 + outer.2 + 1.0 && inner.1 >= outer.1 - 1.0 && inner.1 + inner.3 <= outer.1 + outer.3 + 1.0
}

#[gpui_kit::test]
fn a_wait_has_its_line_in_the_frame_it_is_told_in_with_the_count_the_try_and_a_stop_inside_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 860.0, 900.0);
    let boxes = hear(cx, handle, &terminal, &view, vec![waits(1, Some(8))]);
    let (line, last) = (boxes["chat-live-line"], boxes["msg-box-0"]);
    assert_eq!(says(&boxes), Some("retrying"), "no 300 ms to wait for: {:?}", names(&boxes));
    for name in ["chat-live-verb", "chat-live-count", "chat-live-tries", "chat-live-stop"] {
        assert!(boxes.contains_key(name), "{name} is drawn: {:?}", names(&boxes));
    }
    assert!(lies_in(boxes["chat-live-stop"], line), "the Stop is inside the line: {:?} in {line:?}", boxes["chat-live-stop"]);
    // MENDED to the new fact (b2492, his A987a): the air over the line is `AIR` (12) where it was 4, so the slack of this pin (the air and 8 points) goes up with it: it was 0 to 12.
    let air = line.1 - (last.1 + last.3);
    assert!((0.0..=crate::chat_ui::live_line::AIR + 8.0).contains(&air), "the line is just under the last row, {air} points: {line:?} under {last:?}");
    assert!(line.3 <= 28.0, "one line, not a box of lines: {line:?}");
    assert!(!boxes.contains_key("chat-edge"), "the line says the wait and the pill does not say the work beside it (A933a)");
}

#[gpui_kit::test]
fn a_press_on_the_stop_of_the_line_says_stop_to_the_agent_once(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 860.0, 900.0);
    hear(cx, handle, &terminal, &view, vec![waits(1, Some(8))]);
    let said = cx
        .update_window(handle, |_, window, cx| {
            forget_told();
            click_on(window, cx, "chat-live-stop");
            window.render_frame(cx);
            said_so()
        })
        .unwrap();
    assert_eq!(said, vec![chat::Input::Cancel], "one Stop, the one that the pill's button says");
}

#[gpui_kit::test]
fn the_count_goes_down_as_the_engine_tells_it_and_the_words_stand(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 860.0, 900.0);
    hear(cx, handle, &terminal, &view, vec![waits(1, Some(8))]);
    let count_before = crate::probe::drawn_of("chat-live-count").expect("the count is drawn").2;
    let boxes = hear(cx, handle, &terminal, &view, vec![waits(1, Some(7))]);
    assert_eq!(says(&boxes), Some("retrying"), "{:?}", names(&boxes));
    assert!(boxes.contains_key("chat-live-count") && boxes.contains_key("chat-live-stop"), "{:?}", names(&boxes));
    let count_after = boxes["chat-live-count"].2;
    assert!((count_before - count_after).abs() < 1.0, "the same width for the same number of digits: {count_before} and {count_after}");
}

#[gpui_kit::test]
fn the_try_that_went_has_no_count_and_no_stop_and_says_which_try_it_is(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 860.0, 900.0);
    hear(cx, handle, &terminal, &view, vec![waits(1, Some(8))]);
    let boxes = hear(cx, handle, &terminal, &view, vec![waits(1, None)]);
    // MENDED to the new fact (fix450, his A937c): the agent has said nothing since the message, so the try that follows the wait says what the turn knows, `Planning
    // next moves` (it said `Working`), and which try it is.
    assert_eq!(says(&boxes), Some("planning-next-moves"), "the agent has said nothing: {:?}", names(&boxes));
    assert!(boxes.contains_key("chat-live-tries"), "it says which try it is: {:?}", names(&boxes));
    assert!(!boxes.contains_key("chat-live-count") && !boxes.contains_key("chat-live-stop"), "no count, no Stop: {:?}", names(&boxes));
}

#[gpui_kit::test]
fn the_tries_are_gone_when_the_agent_goes_on_and_the_line_is_gone_when_the_turn_ends(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 860.0, 900.0);
    hear(cx, handle, &terminal, &view, vec![waits(2, None)]);
    let said = hear(cx, handle, &terminal, &view, vec![Event::Said { text: "I am back.".into(), fresh: true }]);
    assert!(!said.contains_key("chat-live-tries"), "the agent went on, and no word of the tries is left: {:?}", names(&said));
    let over = hear(cx, handle, &terminal, &view, vec![Event::Done { how: How::Fine, words: "Done".into(), secs: 4 }]);
    assert!(!over.keys().any(|name| name.starts_with("chat-live-")), "the turn is over: {:?}", names(&over));
}

#[gpui_kit::test]
fn a_wait_that_ends_in_a_failure_leaves_the_card_of_today_and_no_line(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 860.0, 900.0);
    hear(cx, handle, &terminal, &view, vec![waits(1, Some(8))]);
    let failed = hear(
        cx,
        handle,
        &terminal,
        &view,
        vec![Event::Note { text: "529 overloaded_error: Overloaded".into(), bad: true }, Event::Done { how: How::Failed, words: "Failed".into(), secs: 2 }],
    );
    assert!(!failed.keys().any(|name| name.starts_with("chat-live-")), "{:?}", names(&failed));
    assert!(failed.contains_key("chat-retry"), "Try again is there, as it was before the tries: {:?}", failed.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
}

#[gpui_kit::test]
fn in_a_narrow_pane_the_line_is_one_line_inside_the_window_with_its_stop(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 420.0, 760.0);
    hear(cx, handle, &terminal, &view, vec![waits(1, Some(8))]);
    let boxes = drawn(cx, handle, &view, 420.0, 760.0);
    let line = boxes["chat-live-line"];
    assert!(line.0 >= 0.0 && line.0 + line.2 <= 420.0 + 1.0, "the line does not run out of the window: {line:?}");
    assert!(line.3 <= 28.0, "and is one line: {line:?}");
    assert!(lies_in(boxes["chat-live-stop"], line), "with its Stop inside it: {:?} in {line:?}", boxes["chat-live-stop"]);
}

#[gpui_kit::test]
fn the_pill_of_omp_s_own_retry_is_the_one_that_speaks_and_the_wait_of_the_engine_does_not_draw_over_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let notice = Event::Thought { text: "\n[Retrying (1/10) in 30000ms: 429 Rate limit reached for requests]\n".into() };
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 860.0, 900.0);
    let boxes = hear(cx, handle, &terminal, &view, vec![notice]);
    assert!(boxes.contains_key("chat-retry-line"), "the pill says it: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
    assert!(!boxes.keys().any(|name| name.starts_with("chat-live-")), "and the line is not there: {:?}", names(&boxes));
}
