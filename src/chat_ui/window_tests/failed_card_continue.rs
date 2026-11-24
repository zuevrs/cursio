//! `Continue` beside `Try again` on the card of a failed turn that wrote something (b3290, his A1065a: Cursor's failed turn offers to go on from where it stopped, and the last `Stopped`
//! line already does, `continue_beside_retry.rs`). `Try again` keeps its word and stays the first button; a turn that wrote nothing has nothing to go on from, so it has no `Continue`.

use super::*;
use crate::chat::{Event, How};

const BAD: &str = "it failed: Connection reset by peer";

/// A turn that said something and then failed.
fn failed_after_writing() -> Vec<Event> {
    vec![
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "I will look at the build first.".into(), fresh: true },
        Event::Done { how: How::Failed, words: BAD.into(), secs: 192 },
    ]
}

/// A turn that failed before the agent wrote anything.
fn failed_before_writing() -> Vec<Event> {
    vec![
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Done { how: How::Failed, words: BAD.into(), secs: 3 },
    ]
}

#[gpui_kit::test]
fn a_failed_turn_that_wrote_something_offers_continue_after_try_again_in_its_card_and_the_press_tells_the_agent_to_go_on_once(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, failed_after_writing());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        let names = || boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>();
        assert!(boxes.contains_key("chat-error-card"), "the card is there: {:?}", names());
        let (retry, go) = (boxes["chat-retry"], *boxes.get("chat-failed-continue").unwrap_or_else(|| panic!("Continue is drawn: {:?}", names())));
        assert!(go.0 > retry.0, "Continue stands after Try again, which stays the first: {go:?} {retry:?}");
        assert!(!boxes.contains_key("chat-stopped-continue"), "the stopped line's own button is not drawn for a failure: {:?}", names());
        forget_told();
        click_on(window, cx, "chat-failed-continue");
        // The press has said the question, and the card has done what it was for: it is put away until the agent takes the words up (`error_card`), so one press is one try and a second has no
        // button to land on.
        let after = frames_of(window, cx);
        assert!(
            !after.contains_key("chat-error-card") && !after.contains_key("chat-failed-continue") && !after.contains_key("chat-retry"),
            "the card is put away by the press: {:?}",
            after.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>()
        );
    })
    .unwrap();
    let says: Vec<chat::Input> = said_so().into_iter().filter(|input| matches!(input, chat::Input::Say { .. })).collect();
    assert_eq!(says.len(), 1, "Continue says its words once: {says:?}");
    assert!(
        matches!(&says[0], chat::Input::Say { text, files } if text == crate::chat_ui::continue_where::press_words("Claude Code") && files.is_empty()),
        "the words that the stopped line's press says (`press_words`), as the person's own message: {says:?}"
    );
}

#[gpui_kit::test]
fn a_failed_turn_that_wrote_nothing_offers_try_again_and_no_continue(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, failed_before_writing());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        let names = || boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>();
        assert!(boxes.contains_key("chat-retry"), "Try again is there: {:?}", names());
        assert!(!boxes.contains_key("chat-failed-continue"), "a turn that wrote nothing has nothing to go on from: {:?}", names());
    })
    .unwrap();
}
