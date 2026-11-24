//! `Continue` on the last `Stopped` line (b2045): beside `Try again`, only on the last turn and only after his own Stop, and
//! the press tells the agent to go on, once (`continue_where`: the press is the one of the strip that offers it where a restart cut a turn).

use super::turn_end_lines::failed_after;
use super::*;
use crate::chat::{Event, How};

fn stopped_after(secs: u64) -> Vec<Event> {
    vec![
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "I will look at the build first.".into(), fresh: true },
        Event::Done { how: How::Stopped, words: "cancelled".into(), secs },
    ]
}

#[gpui_kit::test]
fn the_last_stopped_line_offers_continue_beside_try_again_and_the_press_tells_the_agent_to_go_on_once(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, stopped_after(192));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        assert!(boxes.keys().any(|name| name.starts_with("chat-stopped-line-")), "the turn that was stopped ends in its line: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
        let (retry, go) = (boxes["chat-retry"], boxes["chat-stopped-continue"]);
        assert!(go.0 >= retry.0 + retry.2 - 0.5, "Continue stands after Try again: {go:?} {retry:?}");
        assert!((go.1 - retry.1).abs() <= 1.5 && (go.3 - retry.3).abs() <= 1.5, "on the same line and as tall: {go:?} {retry:?}");
        forget_told();
        // A double press, before the agent has taken the first: one try.
        click_on(window, cx, "chat-stopped-continue");
        click_on(window, cx, "chat-stopped-continue");
    })
    .unwrap();
    let says: Vec<chat::Input> = said_so().into_iter().filter(|input| matches!(input, chat::Input::Say { .. })).collect();
    assert_eq!(says.len(), 1, "Continue says its words once: {says:?}");
    assert!(
        matches!(&says[0], chat::Input::Say { text, files } if text.starts_with("Continue where you stopped.") && text.contains("still running") && files.is_empty()),
        "the words that every agent but omp is told (`press_words`: go on, and check before it repeats), as the person's own message: {says:?}"
    );
}

#[gpui_kit::test]
fn a_failed_turn_that_wrote_nothing_offers_try_again_and_no_continue(cx: &mut TestAppContext) {
    // A failure is not his Stop, and a turn that wrote nothing has nothing to go on from: the line offers Try again and nothing else. Mended to the new fact (b3290): a failed turn
    // that wrote something has Continue beside Try again too (`failed_card_continue.rs`); this fixture writes nothing.
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, failed_after(5));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-retry") && !boxes.contains_key("chat-stopped-continue"), "a failed turn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_stopped_turn_that_a_later_turn_followed_has_no_buttons_on_its_line(cx: &mut TestAppContext) {
    let mut said = stopped_after(5);
    said.extend([
        Event::User { text: "never mind, run the tests".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "They pass.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        assert!(boxes.keys().any(|name| name.starts_with("chat-stopped-line-")), "the older stop still has its line: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
        assert!(!boxes.contains_key("chat-stopped-continue") && !boxes.contains_key("chat-retry"), "and no button: only the last turn can go on");
    })
    .unwrap();
}
