//! The card of a field of one line of words stays one row where the Thread has tools to say. The Cursio tools were a chip of the card's row, and a chip of what the Thread was given makes the card
//! the stacked one (`slots::is_of_the_row` leaves it out), so an empty field with its grey hint was two rows high as soon as the Thread had tools worth saying. The hint was never the cause (an
//! empty field is not measured), so these hold both: with the hint over an empty field and with words in it, with the tools to say and without them, the card is as high as the card of a plain
//! Thread, and a chip of what the Thread was given still makes the stacked card, which is how the cause was found. They pin no look: no size, no colour, no word. No agent runs: the Thread
//! is told by hand.

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::Boxes;
use super::menus_and_slash::{names_with, slash_window};
use super::*;
use crate::chat::How;

/// An agent that is up in `/w` and has done one turn: the field stands at the foot of the pane, empty.
fn a_turn() -> Vec<Event> {
    vec![
        Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "tidy the notes".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done, nothing was left over.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// The window `width` by `height` drawn until it settles, once the clock has gone past the glide of the field, and the boxes of what is named in it.
fn settled(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    let mut drawn = || {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
        for _ in 0..4 {
            window.render_frame(cx);
        }
        crate::probe::forget();
        window.render_frame(cx);
        boxes_drawn()
    };
    let _ = drawn();
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    drawn()
}

/// How high the card of the field is in a Thread of Claude Code, with `words` in the field (the grey hint stands over it where there are none), the tools of the Thread said where `tools`
/// is given, and one thing that the Thread was allowed for the session where `allowed`.
fn card_height(cx: &mut TestAppContext, words: &str, tools: Option<&str>, allowed: bool) -> f32 {
    let (_guard, handle, _terminal, view) = slash_window(cx, a_turn());
    view.update(cx, |view, cx| {
        view.tools = tools.map(str::to_string);
        view.plain_tools = None;
        if allowed {
            view.session_allowed_tools.insert("execute:cargo test".to_string());
        }
        cx.notify();
    });
    if !words.is_empty() {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value(words, window, cx)))).unwrap();
    }
    let boxes = cx.update_window(handle, |_, window, cx| settled(window, cx, 900.0, 700.0)).unwrap();
    assert!(!boxes.contains_key("chat-footer-tools"), "the tools are no chip of the card: {:?}", names_with(&boxes, "chat-footer"));
    boxes.get("chat-field").unwrap_or_else(|| panic!("the card is drawn: {:?}", names_with(&boxes, "chat-"))).3
}

#[gpui_kit::test]
fn the_card_of_an_empty_field_is_as_high_with_the_tools_to_say_as_without_them_with_the_hint_and_with_words_in_it(cx: &mut TestAppContext) {
    const TOOLS: &str = "panes and tabs (read only)";
    for words in ["", "write a snake in python"] {
        let plain = card_height(cx, words, None, false);
        let given = card_height(cx, words, Some(TOOLS), false);
        assert!((plain - given).abs() <= 0.5, "{words:?}: the card is {given} points high with tools to say and {plain} without them");
    }
}

#[gpui_kit::test]
fn a_chip_of_what_the_thread_was_given_still_makes_the_card_the_stacked_one_with_the_hint_as_with_words(cx: &mut TestAppContext) {
    // What was found when the cause was asked: the chip is what makes the card taller, and the hint over the empty field does no part in it (the empty field is as high as the one with words).
    for words in ["", "write a snake in python"] {
        let plain = card_height(cx, words, None, false);
        let allowed = card_height(cx, words, None, true);
        assert!(allowed > plain + 0.5, "{words:?}: a chip of what was allowed makes the card taller: {allowed} points against {plain}");
    }
    let (empty, written) = (card_height(cx, "", None, false), card_height(cx, "write a snake in python", None, false));
    assert!((empty - written).abs() <= 0.5, "the hint over an empty field is no second line: {empty} points with it and {written} with words in the field");
}
