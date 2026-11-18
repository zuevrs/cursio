//! The quiet of a start is six seconds (his A998d: «когда выбираешь агента и показывается его загрузка - starting omp допустим. на сколько это вообще надо пользователю.
//! как другие делают?», the second time he asks it after A709). The two seconds of build240 were shorter than the starts that a person's own window has: omp, Claude Code
//! and Codex came up in 3.6 to 4.7 s there, so `Starting omp…` stood on the screen for one or two seconds of each of them and was taken back. Nothing that he has seen in another
//! app says anything at the open of a Thread, so the line comes only where a start is no ordinary one: six seconds in, where it also begins to count its seconds
//! (`cards::COUNT_FROM`), and so it comes as `Starting omp… 6s`. What stays as it was: the field takes words from the first frame, a message said during the start waits and goes
//! when the agent is up, a start that failed is its card at once, and a start that goes on for too long is the Thread's own sentence (`chat_states::words::DID_NOT_START`).
//! No agent runs: the Thread is told by hand, on the window's motion clock, which the test moves.

use super::edit_and_revert::Boxes;
use super::*;
use crate::chat::Event;
use crate::chat_ui::cards::{COUNT_FROM, starting_words_at};
use crate::chat_ui::live_line::START_AFTER;
use std::time::Duration;

const WHO: &str = "omp";

fn hello(ready: bool) -> Event {
    Event::Hello { who: WHO.into(), cwd: "/w".into(), ready, session: ready.then(|| "s-1".to_string()) }
}

/// A Thread that is new: nothing said, and its agent not up. The room says the start, under the field that stands in the middle.
fn a_new_thread() -> Vec<Event> {
    vec![Event::Reset, hello(false)]
}

/// A Thread that has a row and whose agent is not up (a switch of agent, a Thread that goes back to a session it knows): the line stands under the last row.
fn a_thread_with_a_row() -> Vec<Event> {
    vec![Event::Reset, hello(false), Event::User { text: "an earlier question".into(), queued: false, files: Vec::new() }]
}

/// The window drawn a few frames, at the time that it is, and the boxes that are named in the last of them.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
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

/// Every sign that a start gives of itself: the room's line with its spinner, the line under the last row, the pill over the field, the card of a session that loads.
fn signs(boxes: &Boxes) -> Vec<&str> {
    let of_a_start = |name: &&str| name.starts_with("chat-live") || name.starts_with("chat-edge") || name.starts_with("chat-starting") || name.starts_with("chat-state-loading");
    boxes.keys().map(String::as_str).filter(of_a_start).collect()
}

/// The window at `ms` into the start: the clock goes on from where it stood (`gone` is how far in it stood) and a frame is drawn.
fn at(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, gone: &mut u64, ms: u64) -> Boxes {
    crate::widgets::advance_clock(Duration::from_millis(ms - *gone));
    *gone = ms;
    drawn(cx, handle, view)
}

#[test]
fn the_quiet_is_six_seconds_and_the_line_comes_with_its_count_where_the_count_begins() {
    assert_eq!(START_AFTER, Duration::from_secs(6), "his word: six seconds, which is longer than the starts that his window has (3.6 to 4.7 s)");
    assert_eq!(START_AFTER, COUNT_FROM, "the line comes where the count of its seconds begins, so it never says a short start with a number");
    assert_eq!(starting_words_at(WHO, None, START_AFTER), "Starting omp\u{2026} 6s", "the line comes as it will go on, with its count");
}

#[gpui_kit::test]
fn an_agent_that_is_up_in_four_and_a_half_seconds_leaves_nothing_to_see_and_the_field_takes_a_word_all_the_while(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    for (what, said) in [("a new Thread", a_new_thread()), ("a Thread with a row", a_thread_with_a_row())] {
        let (_guard, handle, terminal, view) = chat_window(cx, true, said);
        forget_told();
        let mut gone = 0;
        for ms in [0, 100, 2_500, 4_500] {
            let boxes = at(cx, handle, &view, &mut gone, ms);
            assert!(signs(&boxes).is_empty(), "{what}, {ms} ms into the start: nothing says that the agent is on its way: {:?}", signs(&boxes));
            assert!(boxes.contains_key("chat-field"), "{what}, {ms} ms: the field is there to take words");
            if ms == 100 {
                // A tenth of a second in a word is typed: the field takes it and keeps it as a draft, and nothing is sent to an agent that is not up.
                cx.update_window(handle, |_, window, cx| {
                    let focus = gpui_kit::Focusable::focus_handle(&view.read(cx).composer, cx);
                    window.focus(&focus, cx);
                    view.update(cx, |view, cx| view.type_text("while omp starts", window, cx));
                })
                .unwrap();
                assert!(cx.update(|cx| view.read(cx).takes_words(cx)), "{what}: the field takes words while the agent is on its way");
            }
            assert_eq!(cx.update(|cx| view.read(cx).draft(cx)).as_str() == "while omp starts", ms >= 100, "{what}, {ms} ms: the word that was typed stays in the field");
            assert!(said_so().is_empty(), "{what}, {ms} ms: nothing was told to an agent that is not up");
        }
        // The agent answers at 4.5 s: it came up inside the quiet, so there is no sign of the start to take back, however late the next frames are.
        cx.update_window(handle, |_, _, cx| {
            terminal.update(cx, |terminal, cx| terminal.hears(&[hello(true)], cx));
            view.update(cx, |view, cx| view.sync(cx));
        })
        .unwrap();
        for ms in [4_600, 10_500] {
            let boxes = at(cx, handle, &view, &mut gone, ms);
            assert!(signs(&boxes).is_empty(), "{what}, {ms} ms: an agent that came up in time has no start to say: {:?}", signs(&boxes));
        }
    }
}

#[gpui_kit::test]
fn an_agent_that_is_not_up_at_six_seconds_gets_the_line_of_its_start_then_and_not_before(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    for (what, said, name) in [("a new Thread", a_new_thread(), "chat-starting"), ("a Thread with a row", a_thread_with_a_row(), "chat-live-line")] {
        let (_guard, handle, terminal, view) = chat_window(cx, true, said);
        let mut gone = 0;
        for ms in [0, 2_500, 4_500, 5_500] {
            let boxes = at(cx, handle, &view, &mut gone, ms);
            assert!(signs(&boxes).is_empty(), "{what}, {ms} ms into the start: still quiet: {:?}", signs(&boxes));
        }
        let boxes = at(cx, handle, &view, &mut gone, 6_000);
        assert!(boxes.contains_key(name), "{what}, 6 s: the line of the start is there ({name}): {:?}", signs(&boxes));
        assert!(boxes.contains_key("chat-field"), "{what}: and the field did not go anywhere for it");
        assert_eq!(
            cx.update(|cx| view.read(cx).starting_describe(cx)).as_deref(),
            Some("Starting omp\u{2026}"),
            "{what}: it says what it has always said (the count is drawn beside it, `6s`)"
        );
        // The agent answers at 8 s, after the line came: the line goes in the frame that hears it.
        cx.update_window(handle, |_, _, cx| {
            terminal.update(cx, |terminal, cx| terminal.hears(&[hello(true)], cx));
            view.update(cx, |view, cx| view.sync(cx));
        })
        .unwrap();
        let after = at(cx, handle, &view, &mut gone, 8_000);
        assert!(signs(&after).is_empty(), "{what}, 8 s: the agent is up and the line is gone: {:?}", signs(&after));
    }
}
