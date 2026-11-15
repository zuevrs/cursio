//! Where the words of a thought begin, against the rows of the calls that stand beside it (b1809): a call is its picture in a box of 16 points, a gap, and then the verb, so
//! its LABEL begins 24 points in; a thought has no picture before its words (b1697), so its words began where the pictures of the calls do, and the thought's label and the
//! words of its body hung out to the left of every label of the list. They stand under the labels of the calls now, the line of the thought and the words of its body alike.

use super::follow_and_line::began;
use super::thought_line::{a_second, at_rest, ended, message, THIRTY_WORDS};
use super::*;

#[gpui_kit::test]
fn the_label_of_a_thought_and_the_words_of_its_body_begin_where_the_verb_of_the_call_under_it_begins(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let told = vec![message("look at the parser"), Event::Started, Event::Thought { text: THIRTY_WORDS.into() }, began("t1", "Read src/parser.rs", "read"), ended("t1", "Read src/parser.rs")];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        let shut = at_rest(window, cx);
        let names: Vec<_> = shut.keys().filter(|name| name.starts_with("chat-")).collect();
        let label = *shut.get("chat-thinking-label-1").unwrap_or_else(|| panic!("the label of the thought is drawn: {names:?}"));
        let verb = *shut.get("chat-verb-2").unwrap_or_else(|| panic!("the verb of the call is drawn: {names:?}"));
        assert!((label.0 - verb.0).abs() <= 0.5, "the label of the thought begins where the verb of the call does: {label:?} and {verb:?} ({names:?})");
        super::edit_and_revert::click_named(window, cx, "chat-thought-1");
        a_second(window, cx);
        let open = frames_of(window, cx);
        let (label, last, verb) = (open["chat-thinking-label-1"], open["chat-thought-line-1"], open["chat-verb-2"]);
        assert!((last.0 - label.0).abs() <= 0.5, "the words of the body stand where the label does: {last:?} and {label:?}");
        assert!((last.0 - verb.0).abs() <= 0.5, "and where the verb of the call does: {last:?} and {verb:?}");
    })
    .unwrap();
}
