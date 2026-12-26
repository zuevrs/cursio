//! The card of a failed turn on a bad day, as the window draws it. A sign-in that is wanted offers `Sign in` alone, for a retry cannot pass before the sign-in is done; once the person has
//! pressed it, the card offers `Try again` as well, so that the way back to the same Thread is there when they return. A failure that gave no id of a request has `Copy details` as the
//! quiet word of its foot, and the press copies what the card said, as `Copy request ID` does.

use super::*;
use crate::chat::{Event, How};

/// A Thread of `who` whose first turn failed for want of a sign-in.
fn signed_out(who: &str) -> Vec<Event> {
    vec![
        Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(format!("s-{who}")) },
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Done { how: How::Failed, words: "HTTP 401 Unauthorized".into(), secs: 1 },
    ]
}

/// The window at the width of a Thread, drawn, and the names that it draws.
fn drawn(window: &mut Window, cx: &mut App) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    window.resize(gpui_kit::size(px(860.0), px(900.0)));
    window.bounds_changed(cx);
    frames_of(window, cx)
}

#[gpui_kit::test]
fn a_card_that_wants_a_sign_in_offers_try_again_only_once_sign_in_was_pressed(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, signed_out("Claude"));
    cx.update_window(handle, |_, window, cx| {
        let before = drawn(window, cx);
        let names = |boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>| boxes.keys().filter(|name| name.starts_with("chat-")).cloned().collect::<Vec<_>>();
        assert!(before.contains_key("chat-error-sign-in"), "the card offers the sign-in: {:?}", names(&before));
        assert!(!before.contains_key("chat-retry"), "a retry cannot pass before the sign-in is done: {:?}", names(&before));
        click_on(window, cx, "chat-error-sign-in");
        let after = frames_of(window, cx);
        assert!(after.contains_key("chat-error-sign-in"), "the sign-in stays for a second go: {:?}", names(&after));
        assert!(after.contains_key("chat-retry"), "and the way back to this Thread is offered now: {:?}", names(&after));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_failure_that_gave_no_id_has_copy_details_and_the_press_copies_what_the_card_said(cx: &mut TestAppContext) {
    let events = vec![
        Event::User { text: "Fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "I changed the file.".into(), fresh: true },
        Event::Done { how: How::Failed, words: "it failed: 503 Service Unavailable".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, events);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx);
        let names: Vec<&String> = boxes.keys().filter(|name| name.starts_with("chat-error")).collect();
        assert!(boxes.contains_key("chat-error-copy-details"), "the foot has the quiet word: {names:?}");
        assert!(!boxes.contains_key("chat-error-copy-request-id"), "and not the one of an id that there is none of: {names:?}");
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
        click_on(window, cx, "chat-error-copy-details");
        let copied = cx.read_from_clipboard().and_then(|item| item.text()).expect("the press copied something");
        assert!(copied.contains("503 Service Unavailable"), "what the service said is in it: {copied}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_band_of_a_program_that_found_no_node_has_the_button_that_types_the_line_where_the_computer_has_one(cx: &mut TestAppContext) {
    let mut events = vec![claude_settings("default")];
    events.extend(one_turn());
    events.extend([
        Event::Note { text: "the agent ended (exit code 127)".into(), bad: true },
        Event::Note { text: "env: node: No such file or directory".into(), bad: false },
        Event::Over,
    ]);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, events);
    // The line is Homebrew's, so what the band draws is read off the computer the test runs on: the button is there where there is a line to type, and nowhere else.
    let line = crate::welcome::plan::node_install_line();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx);
        let names: Vec<&String> = boxes.keys().filter(|name| name.starts_with("chat-ended")).collect();
        assert!(boxes.contains_key("chat-ended-line"), "the band stands: {names:?}");
        assert_eq!(boxes.contains_key("chat-ended-install-node"), line.is_some(), "{names:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_reopened_thread_offers_a_manual_reconnect_only_for_its_own_login(cx: &mut TestAppContext) {
    use crate::vendors::session_actions::{Route, Said};
    let _state = crate::testkit::scrollsave::use_test_draft_dir("login-card");
    let (_guard, handle, terminal, view) = chat_window(cx, true, signed_out("Claude"));
    let declared = |profile: &str| {
        let mut said = Said::starting(2, "claude", Route::Acp);
        said.on_account(Some(std::path::Path::new(profile)), true);
        Event::Declared { said }
    };
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |term, cx| {
            term.set_draft_scope(Some("assistant-alpha".into()));
            term.hears(&[declared("selected")], cx);
        });
        view.update(cx, |view, cx| view.follow_login(cx));
        drawn(window, cx);
        click_on(window, cx, "chat-error-agent-settings");
        assert!(drawn(window, cx).contains_key("chat-account-reconnect"));
        for (binding, profile, expected) in [
            ("assistant-beta", "selected", false),
            ("assistant-alpha", "neighbor", false),
            ("assistant-alpha", "selected", true),
        ] {
            terminal.update(cx, |term, cx| {
                term.set_draft_scope(Some(binding.into()));
                term.hears(&[declared(profile)], cx);
            });
            view.update(cx, |view, cx| {
                view.login_recovery = Default::default();
                view.follow_login(cx);
                assert_eq!(view.login_pending(cx), expected);
                cx.notify();
            });
            assert_eq!(drawn(window, cx).contains_key("chat-account-reconnect"), expected);
        }
    }).unwrap();
}
