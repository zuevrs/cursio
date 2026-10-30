//! A double click inside a span of code in an agent's answer (`b435`, T3 Code's #26639): what it selects. The kit's selection takes a word
//! by its letters, digits and `_`, so `foo.bar_baz()` was selected as `bar_baz` or `foo` or `(` by where the pointer was, and a name that is
//! copied to be pasted into a command was never the whole of it. The test presses at every few points along the line of the answer, as
//! a hand that is not sure where the glyphs are would, and reads what each press selected.
//!
//! Both tests are red on `par/base` (`["foo", ".", "bar_baz", "(", ")"]`) and are NOT mended, so they are ignored: the unit of a double click is the
//! kit's (`gpui-base` 0.7.3: `TextViewMultiClickKind` and `word_range_at` are `pub(crate)`, `TextView` has no hook for it), and the one thing that the
//! kit selects whole is an inline object, which never wraps and shrinks its font to fit a narrow column (`MeasuredInlineObject::fit_text`), so a long
//! path in code would be drawn small. Take the ignore off when the kit can select a span, or when a span of code may become an object.

use super::*;
use gpui_kit::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, PlatformInput, Pixels, point};

/// A double click at `at`, and the frame after it.
fn double_click(window: &mut Window, cx: &mut App, at: gpui_kit::Point<Pixels>) {
    let (left, none) = (MouseButton::Left, Modifiers::none());
    window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { button: left, position: at, modifiers: none, click_count: 2, first_mouse: false }), cx);
    window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { button: left, position: at, modifiers: none, click_count: 2 }), cx);
    window.render_frame(cx);
}

/// What a double click selects at each of the places along the line of the answer `name`, `from` points from its left edge in steps of
/// three points: the selections that were something, one after the other, one for each run of places that gave the same.
fn selected_along(window: &mut Window, cx: &mut App, name: &str, from: f32, steps: usize) -> Vec<String> {
    let boxes = frames_of(window, cx);
    let answer = boxes.get(name).copied().unwrap_or_else(|| panic!("{name} is drawn: {:?}", boxes.keys().collect::<Vec<_>>()));
    let y = px(answer.1 + answer.3 / 2.0);
    let mut seen: Vec<String> = Vec::new();
    for step in 0..steps {
        double_click(window, cx, point(px(answer.0 + from + step as f32 * 3.0), y));
        let selected = gpui_kit::base::TextSelection::selected_text(window, cx);
        gpui_kit::base::TextSelection::clear(window, cx);
        window.render_frame(cx);
        if !selected.is_empty() && seen.last() != Some(&selected) {
            seen.push(selected);
        }
    }
    seen
}

fn answer_window(cx: &mut TestAppContext, words: &str) -> (WindowGuard, AnyWindowHandle) {
    let said = vec![
        Event::User { text: "which call".into(), queued: false, files: Vec::new() },
        Event::Said { text: words.into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(600.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
    })
    .unwrap();
    (guard, handle)
}

#[gpui_kit::test]
#[ignore = "b435: the kit selects a word of the span; it has no hook for the unit of a double click (see the head of this file)"]
fn a_double_click_inside_a_span_of_code_in_an_answer_selects_the_whole_span(cx: &mut TestAppContext) {
    let (_guard, handle) = answer_window(cx, "`foo.bar_baz()`");
    cx.update_window(handle, |_, window, cx| {
        let seen = selected_along(window, cx, "chat-said-1", 0.0, 60);
        assert_eq!(seen, ["foo.bar_baz()"], "every press on the span took all of it, and none took part of it");
    })
    .unwrap();
}

#[gpui_kit::test]
#[ignore = "b435: the kit selects a word of the span; it has no hook for the unit of a double click (see the head of this file)"]
fn a_double_click_on_a_word_that_is_not_in_code_still_selects_that_word_only(cx: &mut TestAppContext) {
    let (_guard, handle) = answer_window(cx, "Call `foo.bar_baz()` to refresh the cache.");
    cx.update_window(handle, |_, window, cx| {
        let seen = selected_along(window, cx, "chat-said-1", 0.0, 140);
        assert!(seen.contains(&"foo.bar_baz()".to_string()), "the span is taken whole where it is pressed: {seen:?}");
        for word in ["Call", "to", "refresh", "the", "cache"] {
            assert!(seen.contains(&word.to_string()), "{word} is a word of its own: {seen:?}");
        }
        assert!(!seen.iter().any(|selected| selected.contains("foo") && selected != "foo.bar_baz()"), "no press took a part of the span: {seen:?}");
    })
    .unwrap();
}
