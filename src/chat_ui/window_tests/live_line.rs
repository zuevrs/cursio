//! The line after the last row of a Thread at work, in a window (`design18_thread_alive`): that it is not there at Send and comes 300 ms later,
//! stands under the last row and says what the agent does, takes new words only when they have stood for a while, goes in the very frame in
//! which the turn ends and the footer comes, and is never there where the pill, the card over the field or the veil of the pane already
//! speak. What it says in each moment, as data, is in `tests/live_line.rs`. No agent runs: the Thread is told by hand, and the time is the
//! window's motion clock, pinned and moved by the test.

use super::*;
use crate::chat::{Event, How};
use std::collections::BTreeMap;
use std::time::Duration;

type Placed = (f32, f32, f32, f32);
type Boxes = BTreeMap<String, Placed>;

fn message(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

/// A message that has just been sent to an agent that has said nothing.
pub(super) fn at_send() -> Vec<Event> {
    vec![message("fix the build"), Event::Started, Event::Working { doing: None, secs: 0 }]
}

pub(super) fn began(id: &str, title: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None }
}

fn ended(id: &str, title: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: Vec::new(), stopped: false }
}

/// The window drawn a few frames at `width` by `height`, at the time that it is, and the boxes that are named in the last of them.
pub(super) fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32, height: f32) -> Boxes {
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
pub(super) fn hear(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// Time goes by on the window's motion clock, which the line reads.
pub(super) fn pass(ms: u64) {
    crate::widgets::advance_clock(Duration::from_millis(ms));
}

fn names(boxes: &Boxes) -> Vec<&str> {
    boxes.keys().map(String::as_str).filter(|name| name.starts_with("chat-live") || name.starts_with("chat-footer") || name.starts_with("msg-")).collect()
}

/// The name that says what the line says, if there is a line.
fn says(boxes: &Boxes) -> Option<&str> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-live-says-"))
}

#[gpui_kit::test]
fn the_line_is_not_there_at_send_and_comes_three_hundred_milliseconds_after_it_under_the_last_row(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_send());
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(!boxes.contains_key("chat-live-line"), "no line at Send: {:?}", names(&boxes));
    pass(299);
    assert!(!drawn(cx, handle, &view, 860.0, 900.0).contains_key("chat-live-line"), "not yet at 299 ms");
    pass(1);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    let (line, last) = (boxes["chat-live-line"], boxes["msg-box-0"]);
    // MENDED to the new fact (fix450, his A937c): a turn that has said nothing since its message says what it knows, `Planning next moves`; it said `Working`.
    assert_eq!(says(&boxes), Some("planning-next-moves"), "an agent that has said nothing since the message is planning its next moves: {:?}", names(&boxes));
    assert!(boxes.contains_key("chat-live-verb"), "the verb is named: {:?}", names(&boxes));
    // MENDED to the new fact (b2492, his A987a): the air over the line is `AIR` (12), where it was 4 (the pitch under the last row is Cursor's 36, `ROOM`), so the slack of this pin
    // (the air and 8 points) goes up with it: the range was 0 to 12.
    let air = line.1 - (last.1 + last.3);
    assert!((0.0..=crate::chat_ui::live_line::AIR + 8.0).contains(&air), "the line is just under the last row, {air} points: {line:?} under {last:?}");
    assert!(line.3 <= crate::chat_ui::live_line::ROOM, "one line, not a box of lines: {line:?}");
    assert!(!boxes.contains_key("chat-edge"), "the pill is gone while the line stands (A933a)");
}

#[gpui_kit::test]
fn the_line_fades_in_over_a_hundred_and_fifty_milliseconds_and_the_probe_is_told_each_step_of_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(300);
    drawn(cx, handle, &view, 860.0, 900.0);
    let opacity = || crate::probe::drawn_of("chat-live-line").expect("the line is drawn").4;
    assert!(opacity() < 0.05, "the frame in which it comes has it not yet seen: {}", opacity());
    pass(75);
    drawn(cx, handle, &view, 860.0, 900.0);
    assert!(opacity() > 0.05 && opacity() < 0.99, "part of the way through it is part seen: {}", opacity());
    pass(75);
    drawn(cx, handle, &view, 860.0, 900.0);
    assert!(opacity() > 0.99, "after 150 ms it is whole: {}", opacity());
}

#[gpui_kit::test]
fn the_line_says_what_the_agent_does_and_takes_the_words_of_a_call_only_after_the_words_that_stand_have_stood_twelve_hundred_milliseconds(cx: &mut TestAppContext) {
    // MENDED to the new fact of b2032 (say it once): where a call has a row of its own, that row says the work by its shimmer and the line keeps quiet
    // (`say_it_once.rs`), so the words of a call are pinned where only the line can say them: a call inside a run that is shut (`grouped_window`: the run is
    // one line of its own words that says how many, not which). MENDED again to the new fact of b2491 (his A987a, Cursor's `minHoldMs`): the words that stand stay 1200 ms from
    // the frame in which they came in (it was 300 ms from the frame that first saw the new words), so each wait below is 1200 ms less one and one.
    let _clock = crate::widgets::step_clock_in_test();
    let told = vec![message("fix the build"), Event::Started, Event::Working { doing: None, secs: 0 }, began("t0", "Read src/lib.rs", "read"), ended("t0", "Read src/lib.rs")];
    let (_guard, handle, terminal, view) = grouped_window(cx, true, told);
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(300);
    // MENDED to the new fact (fix450, his A937c): where the last row is the result of a call that ended and none goes on, the line says `Planning next moves` (it said `Working`).
    assert_eq!(says(&drawn(cx, handle, &view, 860.0, 900.0)), Some("planning-next-moves"));
    // A call begins: the words that stand (they came in with the line, 300 ms after the first frame) stay until they have stood for 1200 ms, then they are the call's.
    hear(cx, handle, &terminal, &view, vec![began("t1", "Read src/main.rs", "read")]);
    pass(299);
    assert_eq!(says(&drawn(cx, handle, &view, 860.0, 900.0)), Some("planning-next-moves"), "a call that is a moment old is not yet the words");
    pass(1199 - 299);
    assert_eq!(says(&drawn(cx, handle, &view, 860.0, 900.0)), Some("planning-next-moves"), "the words stand 1200 ms: one less is still the old");
    pass(1);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(says(&boxes), Some("reading-src-main-rs"), "{:?}", names(&boxes));
    // It ends, and the next begins a moment later: the line never says that it is planning in between (a gap of a moment has no words, as it had none).
    hear(cx, handle, &terminal, &view, vec![ended("t1", "Read src/main.rs")]);
    pass(100);
    assert_eq!(says(&drawn(cx, handle, &view, 860.0, 900.0)), Some("reading-src-main-rs"), "the words of a call that is over wait a while before they go");
    hear(cx, handle, &terminal, &view, vec![began("t2", "cargo test", "execute")]);
    pass(1099);
    assert_eq!(says(&drawn(cx, handle, &view, 860.0, 900.0)), Some("reading-src-main-rs"));
    pass(1);
    assert_eq!(says(&drawn(cx, handle, &view, 860.0, 900.0)), Some("running-cargo-test"));
}

#[gpui_kit::test]
fn a_thought_that_is_the_last_word_is_thinking(cx: &mut TestAppContext) {
    // MENDED to the new fact of b2032 (say it once): a thought that has a row says itself by that row's shimmer and the line keeps quiet (`say_it_once.rs`), so the
    // line's `thinking` is pinned where the Thread is set to leave thoughts out and no row can say it.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_thoughts_shown(false, cx))).unwrap();
    hear(cx, handle, &terminal, &view, vec![Event::Thought { text: "Mapping the loader".into() }]);
    pass(300);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(says(&boxes), Some("thinking"), "{:?}", names(&boxes));
}

#[gpui_kit::test]
fn the_line_goes_in_the_frame_in_which_the_turn_ends_and_the_footer_comes(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // MENDED to the new fact (b2493, his A987a «Writing нет»): the Thread ended with the agent's own text, under which the line said `Writing`; it is silent there now, so the turn
    // is told as it stood between two calls, with the result of the last one as its last row, where the line says `Planning next moves`. The pin is as it was.
    let told = vec![message("fix the build"), Event::Started, began("t1", "Read src/main.rs", "read"), ended("t1", "Read src/main.rs"), Event::Working { doing: None, secs: 4 }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(500);
    let working = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(working.contains_key("chat-live-line") && !working.keys().any(|name| name.starts_with("chat-footer")), "at work: {:?}", names(&working));
    // One frame after the end of the turn: the footer is in it and the line is not.
    let over = hear(cx, handle, &terminal, &view, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 4 }]);
    assert!(over.keys().any(|name| name.starts_with("chat-footer")), "the footer came in this frame: {:?}", names(&over));
    assert!(!over.keys().any(|name| name.starts_with("chat-live")), "and the line went in it: {:?}", names(&over));
    // And it does not come back while the Thread rests.
    pass(5000);
    let rest = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(!rest.keys().any(|name| name.starts_with("chat-live")), "a finished turn has no line: {:?}", names(&rest));
}

#[gpui_kit::test]
fn a_finished_conversation_has_no_line(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let told = vec![message("hi"), Event::Started, Event::Said { text: "Hello.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    for _ in 0..3 {
        pass(1000);
        let boxes = drawn(cx, handle, &view, 860.0, 900.0);
        assert!(!boxes.keys().any(|name| name.starts_with("chat-live")), "{:?}", names(&boxes));
    }
}

#[gpui_kit::test]
fn there_is_no_line_while_a_question_waits_and_it_comes_back_when_the_agent_goes_on(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(400);
    assert!(drawn(cx, handle, &view, 860.0, 900.0).contains_key("chat-live-line"));
    let ask = Event::Ask {
        id: 21,
        what: AskKind::Question,
        title: "Which parser?".into(),
        details: vec![],
        offers: vec!["Hand-written".into(), "nom".into()],
        shape: chat::Shape::default(),
    };
    let boxes = hear(cx, handle, &terminal, &view, vec![ask]);
    assert!(!boxes.keys().any(|name| name.starts_with("chat-live")), "the card over the field asks, and the line is gone in that frame: {:?}", names(&boxes));
    pass(2000);
    assert!(!drawn(cx, handle, &view, 860.0, 900.0).keys().any(|name| name.starts_with("chat-live")), "it does not stand over a card that asks");
    hear(cx, handle, &terminal, &view, vec![Event::Answered { id: 21, label: Some("nom".into()), ok: true }]);
    assert!(!drawn(cx, handle, &view, 860.0, 900.0).contains_key("chat-live-line"), "the line waits its 300 ms again");
    pass(300);
    assert!(drawn(cx, handle, &view, 860.0, 900.0).contains_key("chat-live-line"));
}

#[gpui_kit::test]
fn there_is_no_line_while_the_pill_says_that_the_provider_is_limiting_requests(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let notice = "\n[Retrying (1/10) in 30000ms: 429 Rate limit reached for requests\nRate limit reached for requests (type=1302)]\n";
    let told = vec![message("say one word"), Event::Started, Event::Working { doing: None, secs: 3 }, Event::Thought { text: notice.into() }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(2000);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(boxes.contains_key("chat-retry-line"), "the pill says it: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
    assert!(!boxes.keys().any(|name| name.starts_with("chat-live")), "so the Thread does not say it again: {:?}", names(&boxes));
}

#[gpui_kit::test]
fn there_is_no_line_in_a_pane_that_is_veiled_while_its_computer_comes_back(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(400);
    assert!(drawn(cx, handle, &view, 860.0, 900.0).contains_key("chat-live-line"));
    cx.update_window(handle, |_, _, cx| terminal.update(cx, |terminal, _| terminal.reconnecting = true)).unwrap();
    assert!(!drawn(cx, handle, &view, 860.0, 900.0).keys().any(|name| name.starts_with("chat-live")), "reconnecting");
    cx.update_window(handle, |_, _, cx| terminal.update(cx, |terminal, _| terminal.reconnecting = false)).unwrap();
    assert!(!drawn(cx, handle, &view, 860.0, 900.0).contains_key("chat-live-line"), "the pane is back: the line waits its 300 ms from this frame");
    pass(300);
    assert!(drawn(cx, handle, &view, 860.0, 900.0).contains_key("chat-live-line"), "and then it is there");
}

// ---- the room, and the text above ----------------------------------------------------------------------------------------------------

/// A long Thread: `turns` finished turns, then a message and the first words of an answer that is still being written.
fn long_thread(turns: usize) -> Vec<Event> {
    let mut told = Vec::new();
    for n in 0..turns {
        told.push(message(&format!("question {n}")));
        told.push(Event::Started);
        told.push(Event::Said { text: format!("answer {n}\n\nthe second paragraph of answer {n}, which is a line or two long"), fresh: true });
        told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    told.push(message("the last question"));
    told.push(Event::Started);
    told.push(Event::Said { text: "The first words of the answer that is being written now.".into(), fresh: true });
    told.push(Event::Working { doing: None, secs: 2 });
    told
}

/// The top of the last answer, by the highest number among the names of the answers.
fn last_answer(boxes: &Boxes) -> (f32, f32, f32, f32) {
    let last = boxes.keys().filter_map(|name| name.strip_prefix("chat-said-")?.parse::<usize>().ok()).max().expect("an answer is drawn");
    boxes[&format!("chat-said-{last}")]
}

/// The window at `width` by `height`, settled with no line: the room of the rest has eased to the size (200 ms) and the line, which waits 300 ms
/// from the first frame, is not yet there. The boxes of that.
fn settled(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32, height: f32) -> Boxes {
    drawn(cx, handle, view, width, height);
    pass(250);
    let boxes = drawn(cx, handle, view, width, height);
    assert!(!boxes.contains_key("chat-live-line"), "250 ms in: not yet");
    boxes
}

/// The line has come (the 300 ms are over) and what moves for it has moved: the boxes of that.
fn with_line(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32, height: f32) -> Boxes {
    pass(100);
    drawn(cx, handle, view, width, height);
    pass(400);
    drawn(cx, handle, view, width, height)
}

fn said_boxes(boxes: &Boxes) -> Vec<(&str, Placed)> {
    boxes.iter().filter(|(name, _)| name.starts_with("chat-said-")).map(|(name, found)| (name.as_str(), *found)).collect()
}

// MENDED to the new fact of the three tests that follow (b2493, his A987a «Writing нет»): the last row of `long_thread` is the agent's own text, under which the line said `Writing`
// and stood under it. The line is silent under the text now (`Facts::writes`: the text is the sign that the agent works), and keeps its room all the same, so that nothing moves
// when it comes or goes. What they pin stands: the text does not move where the pane has room, the end rises once by `ROOM` where it has none, and the room is in view; and no
// line is drawn.
// MENDED again, to the new fact of the commit that keeps a sent message at the end of the Thread: a tall pane no longer keeps a wide empty room under the end while the agent works (the rest
// that held the end half way down the pane went with it), so a long Thread fills a tall pane as it fills a short one and the end rises once by `ROOM` in both (the next test, and `foot_band`
// for every pane). The room of the line costs nothing only where the Thread itself leaves room under its end, and that is what this test draws now: a short Thread in a tall pane.
#[gpui_kit::test]
fn where_the_rest_keeps_room_under_the_end_the_text_does_not_move_when_the_room_of_the_line_comes(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, long_thread(2));
    let before = settled(cx, handle, &view, 860.0, 1000.0);
    let after = with_line(cx, handle, &view, 860.0, 1000.0);
    let (was, is) = (last_answer(&before), last_answer(&after));
    let transcript = before["chat-transcript"];
    assert!(was.1 + was.3 + crate::chat_ui::live_line::ROOM <= transcript.1 + transcript.3, "the Thread leaves room under its end for the line: {was:?} in {transcript:?}");
    assert!(!after.contains_key("chat-live-line"), "the text says the work, so no line is drawn under it: {:?}", names(&after));
    assert!((was.1 - is.1).abs() < 0.5, "the answer stayed where it was: {was:?} then {is:?}; {:?}", said_boxes(&after));
}

#[gpui_kit::test]
fn where_the_pane_keeps_no_room_the_end_is_up_by_the_room_of_the_line_before_the_line_comes_and_does_not_rise_when_it_comes(cx: &mut TestAppContext) {
    // MENDED to the new fact (the room is the turn's from its first frame, `Live::lay_with`): the end rose once by `ROOM` when the line would have come, 300 ms in, and moved the answer
    // that a reader had in view; it is up in the turn's first frame now, with the message that began it, and the line comes into a room that is there and moves nothing.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, long_thread(12));
    let before = settled(cx, handle, &view, 860.0, 560.0);
    let after = with_line(cx, handle, &view, 860.0, 560.0);
    let transcript = after["chat-transcript"];
    let (was, is) = (last_answer(&before), last_answer(&after));
    assert!(!after.contains_key("chat-live-line"), "the text says the work, so no line is drawn under it: {:?}", names(&after));
    assert!((was.1 - is.1).abs() < 0.5, "the end did not rise when the line would have come: {was:?} then {is:?}; {:?}", said_boxes(&after));
    assert!(was.1 + was.3 + crate::chat_ui::live_line::ROOM <= transcript.1 + transcript.3 + 0.5, "the room that the line keeps is in view, under the answer, before the line comes: {was:?}, {transcript:?}");
    assert!(is.1 + is.3 + crate::chat_ui::live_line::ROOM <= transcript.1 + transcript.3 + 0.5, "and after: {is:?}, {transcript:?}");
    pass(5000);
    let later = drawn(cx, handle, &view, 860.0, 560.0);
    assert!((last_answer(&later).1 - is.1).abs() < 0.5, "and it stays there");
}

#[gpui_kit::test]
fn the_line_is_silent_under_an_answer_that_is_being_written_and_the_answer_does_not_move_for_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![message("write it"), Event::Started, Event::Said { text: "One paragraph.".into(), fresh: true }, Event::Working { doing: None, secs: 1 }]);
    settled(cx, handle, &view, 860.0, 900.0);
    let one = with_line(cx, handle, &view, 860.0, 900.0);
    let answer = last_answer(&one);
    // fix450 (his A937c) had the line say `Writing` here; b2493 (his A987a «Writing нет») has it say nothing while the answer streams.
    assert!(!one.contains_key("chat-live-line") && says(&one).is_none(), "the last row is the agent's own text, so the line says no word: {:?}", names(&one));
    // More text comes: the answer grows, the top of the answer where it was.
    hear(cx, handle, &terminal, &view, vec![Event::Said { text: "\n\nAnother paragraph, then a third.".into(), fresh: false }]);
    // MENDED in r97 to the new fact of `design20_thread_reveal`: the words of an answer that is being written come into view at the pace of
    // `reveal`, which reads the EXECUTOR's clock (a test that steps `widgets::now()` with `pass` does not move it: before r97 the second
    // paragraph was in view in the next frame), so the pace is stepped the way its own tests step it (`reveal/tests.rs`, `step`) until all is
    // in view (the pace's longest wait for one burst is a third of a second); then the end of the list glides to its new height over a moment.
    for _ in 0..40 {
        cx.executor().advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
        drawn(cx, handle, &view, 860.0, 900.0);
    }
    pass(400);
    let two = drawn(cx, handle, &view, 860.0, 900.0);
    let grown = last_answer(&two);
    assert!((grown.1 - answer.1).abs() < 0.5, "the top of the answer did not move: {answer:?} then {grown:?}");
    assert!(grown.3 > answer.3 + 10.0, "the answer grew by its second paragraph: {answer:?} then {grown:?}; {:?}", said_boxes(&two));
    assert!(!two.contains_key("chat-live-line"), "and no line comes under it: {:?}", names(&two));
}

// ---- an agent that is alive and says nothing for a minute (fix131, r1) ----------------------------------------------------------------

/// What the quiet part of the line says, from the name of its probe, if the line has it.
fn quiet(boxes: &Boxes) -> Option<&str> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-live-quiet-says-"))
}

/// One second of an agent at work that tells the window only what an engine tells while a provider refuses the requests: the clock of the turn
/// and a heartbeat (`real_checks_2026-10-29.md`, C13: Claude Code sent nothing else for three minutes).
fn beat_for_a_second(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, secs: u64) -> Boxes {
    pass(1000);
    hear(cx, handle, terminal, view, vec![Event::Beat, Event::Working { doing: None, secs }])
}

#[gpui_kit::test]
fn an_agent_that_only_beats_for_a_minute_is_said_to_be_quiet_until_it_tells_anything(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(300);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    // MENDED to the new fact (fix450, his A937c): the agent has told nothing since the message, so the verb is `Planning next moves` where it was `Working`;
    // the notice of its silence is the same.
    assert_eq!((says(&boxes), quiet(&boxes)), (Some("planning-next-moves"), None), "the line has come and the agent has not been quiet for a minute: {:?}", names(&boxes));
    let mut seen = Vec::new();
    for secs in 1..=70u64 {
        let boxes = beat_for_a_second(cx, handle, &terminal, &view, secs);
        seen.push((secs, quiet(&boxes).map(str::to_string)));
        assert_eq!(says(&boxes), Some("planning-next-moves"), "the verb is the same all the time: {:?}", names(&boxes));
    }
    for (secs, said) in &seen {
        assert_eq!(said.is_some(), *secs >= 60, "{secs} s: {said:?}");
    }
    let said = |secs: usize| seen[secs - 1].1.as_deref().map(str::to_string);
    // The words name no agent since the diet of the Thread's lines (its card at the head says whose it is); what stays pinned is the time they count.
    assert!(said(60).is_some_and(|name| name.ends_with("-1m")), "the minute: {:?}", said(60));
    assert!(said(65).is_some_and(|name| name.ends_with("-1m-5s")), "and it counts as the time does: {:?}", said(65));
    assert!(said(70).is_some_and(|name| name.ends_with("-1m-10s")), "{:?}", said(70));
    let boxes = hear(cx, handle, &terminal, &view, vec![Event::Beat]);
    let (line, words) = (boxes["chat-live-line"], boxes["chat-live-quiet"]);
    assert!(line.3 <= 28.0, "one line still, not a box of lines: {line:?}");
    assert!(words.0 >= line.0 && words.0 + words.2 <= line.0 + line.2 + 0.5, "the words are inside the line: {words:?} in {line:?}");
}

#[gpui_kit::test]
fn anything_the_agent_tells_takes_the_quiet_words_away_in_that_frame_and_a_minute_of_silence_brings_them_back(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(300);
    drawn(cx, handle, &view, 860.0, 900.0);
    for secs in 1..=61u64 {
        beat_for_a_second(cx, handle, &terminal, &view, secs);
    }
    assert!(quiet(&hear(cx, handle, &terminal, &view, vec![Event::Beat])).is_some(), "a minute and a second of silence is said");
    // The context's usage is news (a word, a thought, a tool and the usage are), and the verb stays `Planning next moves` (fix450: it was `Working`): only the silence is over.
    let told = hear(cx, handle, &terminal, &view, vec![Event::Usage { used: 1000, size: 200_000, cost: None }]);
    assert_eq!((says(&told), quiet(&told)), (Some("planning-next-moves"), None), "gone in the frame in which it was told: {:?}", names(&told));
    for secs in 62..=120u64 {
        let boxes = beat_for_a_second(cx, handle, &terminal, &view, secs);
        assert_eq!(quiet(&boxes), None, "{secs} s: not a minute since the last word yet");
    }
    let again = beat_for_a_second(cx, handle, &terminal, &view, 121);
    assert!(quiet(&again).is_some_and(|name| name.ends_with("-1m")), "a minute after the last word it is said again, counted from that word: {:?}", quiet(&again));
}

#[gpui_kit::test]
fn a_call_that_goes_on_and_a_wait_that_has_a_stop_say_no_quiet_words(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(300);
    drawn(cx, handle, &view, 860.0, 900.0);
    for secs in 1..=61u64 {
        beat_for_a_second(cx, handle, &terminal, &view, secs);
    }
    assert!(quiet(&hear(cx, handle, &terminal, &view, vec![Event::Beat])).is_some(), "the agent has been quiet for a minute");
    let reading = hear(cx, handle, &terminal, &view, vec![began("t1", "Read src/main.rs", "read")]);
    assert_eq!(quiet(&reading), None, "a tool that begins is news, and while it runs its row says what it does and the line keeps quiet (b2032): {:?}", names(&reading));
    for secs in 62..=130u64 {
        let boxes = beat_for_a_second(cx, handle, &terminal, &view, secs);
        assert_eq!(quiet(&boxes), None, "{secs} s: a call that goes on is no silence, however long it takes");
    }
    hear(cx, handle, &terminal, &view, vec![ended("t1", "Read src/main.rs")]);
    for secs in 131..=191u64 {
        beat_for_a_second(cx, handle, &terminal, &view, secs);
    }
    assert!(quiet(&hear(cx, handle, &terminal, &view, vec![Event::Beat])).is_some(), "silent again after the call, for a minute and a second");
    let waiting = hear(cx, handle, &terminal, &view, vec![Event::Retrying { attempt: 1, of: 3, left: Some(8) }]);
    assert_eq!((says(&waiting), quiet(&waiting)), (Some("retrying"), None), "a wait that has its Stop says its own words: {:?}", names(&waiting));
    assert!(waiting.contains_key("chat-live-stop"), "{:?}", names(&waiting));
}

#[gpui_kit::test]
fn in_a_narrow_pane_the_quiet_words_are_cut_by_an_ellipsis_and_the_line_stays_one_line(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 300.0, 700.0);
    pass(300);
    drawn(cx, handle, &view, 300.0, 700.0);
    for secs in 1..=70u64 {
        beat_for_a_second(cx, handle, &terminal, &view, secs);
    }
    let boxes = drawn(cx, handle, &view, 300.0, 700.0);
    let (line, words) = (boxes["chat-live-line"], boxes["chat-live-quiet"]);
    assert!(quiet(&boxes).is_some_and(|name| name.ends_with("-1m-10s")), "{:?}", names(&boxes));
    assert!(line.3 <= 28.0, "the line is one line at 300 points: {line:?}");
    // MENDED to the new fact (b2492, his A987a): the words are 14 points now and one line of them is 22 high, where it was 17 in 12.5; two lines would be 44, so the line of 24 is what a cut line fits.
    assert!(words.3 <= 24.0, "and the words are one line of it, cut and not wrapped: {words:?}");
    assert!(words.0 + words.2 <= line.0 + line.2 + 0.5, "they stop at the edge of the line: {words:?} in {line:?}");
}
