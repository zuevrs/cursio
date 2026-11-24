//! The switch for the grey prediction of what the person writes next (`suggest_next`, on unless the file says it is off; AIR `promptSuggestions`, `suggest.rs`): a Thread that is made under a file
//! that turns it off has no prediction in its empty field, no quiet `Tab` key at the end of the line, and a `Tab` that is what it always was (nothing is put in the field); a file that says nothing, or
//! says it is on, has the prediction as every Thread had it. A Thread that is open and is told the switch after it was made is `live` below. A stand-in session, never a real agent.

use super::*;
use crate::chat::How;
use crate::config::Config;

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// A Thread of an agent that has done a turn and is at rest, and what it predicts that the person writes next.
fn a_prediction() -> Vec<Event> {
    vec![
        Event::Hello { who: "Codex".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: String::new(), secs: 3 },
        Event::Suggestion { text: Some("run the tests again".into()) },
    ]
}

/// The window at 760 points, drawn until it settles.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 760.0)).expect("the window is open")
}

/// A Thread that is made under this file: whether the quiet key stands at the end of its field's line, and what the field says.
fn made_under(cx: &mut TestAppContext, file: &str) -> (bool, String) {
    let config = Config::parse(file).unwrap_or_else(|error| panic!("{file:?} is a file: {error}"));
    let (_guard, handle, _terminal, view) = with_test_config(config, || chat_window(cx, true, a_prediction()));
    let key = drawn(cx, handle).contains_key("chat-suggestion-tab");
    (key, cx.update(|cx| view.read(cx).says.clone()))
}

#[gpui_kit::test]
fn a_file_that_says_nothing_or_says_on_has_the_prediction_in_the_field_and_a_file_that_turns_it_off_has_none(cx: &mut TestAppContext) {
    for file in ["", "suggest_next = true"] {
        let (key, says) = made_under(cx, file);
        assert!(key && says == "run the tests again", "{file:?}: the prediction stands in the field with its quiet key: {key} {says:?}");
    }
    let (key, says) = made_under(cx, "suggest_next = false");
    assert!(!key, "off: the quiet Tab key is not drawn");
    assert_ne!(says, "run the tests again", "off: the field says its ordinary words and not the prediction: {says:?}");
    assert!(!says.is_empty(), "and it says some: {says:?}");
}

#[gpui_kit::test]
fn a_thread_that_is_open_takes_the_switch_with_no_restart_and_has_the_prediction_again_when_it_is_back_on(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_prediction());
    assert!(drawn(cx, handle).contains_key("chat-suggestion-tab"), "a Thread that is made under a file that says nothing offers the prediction");
    cx.update(|cx| view.update(cx, |view, cx| view.set_suggest_next(false, cx)));
    assert!(!drawn(cx, handle).contains_key("chat-suggestion-tab"), "told that it is off, the quiet key is gone");
    assert_ne!(cx.update(|cx| view.read(cx).says.clone()), "run the tests again", "and the field says its ordinary words");
    cx.update(|cx| view.update(cx, |view, cx| view.set_suggest_next(true, cx)));
    assert!(drawn(cx, handle).contains_key("chat-suggestion-tab"), "told that it is on again, the prediction is there again");
    assert_eq!(cx.update(|cx| view.read(cx).says.clone()), "run the tests again");
}

#[gpui_kit::test]
fn with_it_off_tab_puts_nothing_in_the_field_where_with_it_on_it_puts_the_prediction(cx: &mut TestAppContext) {
    for (file, want) in [("", "run the tests again"), ("suggest_next = false", "")] {
        let config = Config::parse(file).expect("a file");
        let (_guard, handle, _terminal, view) = with_test_config(config, || chat_window(cx, true, a_prediction()));
        drawn(cx, handle);
        cx.update_window(handle, |_, window, cx| {
            let focus = view.read(cx).focus.clone();
            window.focus(&focus, cx);
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        cx.simulate_keystrokes(handle, "tab");
        cx.run_until_parked();
        assert_eq!(cx.update(|cx| view.read(cx).draft(cx)), want, "{file:?}: what Tab put in the field");
    }
}
