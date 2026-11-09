//! The words of an answer as they come out of its Markdown, read where a person reads them: what a selection holds and what Copy puts on the clipboard
//! (b448; bb mended three rows in a few days, #6487, #6377 and #6338, where a copy gave Markdown or an escaped link and not the words that are on the
//! screen). The kit builds the text of a selection from what its rendered inline state holds, so these tests write the words out as a person sees them;
//! `selection_bar_keys` compares the clipboard with what the bar itself holds, and a bar that held the Markdown would pass it.

use super::*;
use crate::chat::How;
use crate::testkit::chords;

pub(super) fn answered(text: &str) -> Vec<Event> {
    vec![
        Event::User { text: "show me".into(), queued: false, files: Vec::new() },
        Event::Said { text: text.into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// What the bar over the selection holds and what Copy puts on the clipboard, when all of the answer is selected by a drag from one corner of its row
/// to the other (the release is judged in the next turn of the window).
pub(super) fn selected_and_copied(cx: &mut TestAppContext, markdown: &str) -> (String, String) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, answered(markdown));
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let row = frames_of(window, cx)["chat-said-1"];
        window.drag(gpui_kit::point(px(row.0 + 1.0), px(row.1 + 2.0)), gpui_kit::point(px(row.0 + row.2 - 2.0), px(row.1 + row.3 - 2.0)), cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-selection-menu"), "the drag brings the bar: {:?}", boxes.keys().collect::<Vec<_>>());
        let held = view.read(cx).picked.as_ref().map(|picked| picked.text.clone()).expect("the bar holds the words that were selected");
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
        window.press(&chords::secondary("c"), cx);
        let copied = cx.read_from_clipboard().and_then(|item| item.text()).expect("something was copied");
        (held, copied)
    })
    .unwrap()
}

/// The words with every run of white space as one space: where two blocks of an answer meet the kit puts what it likes (a blank line, a line), and the
/// tests below are about the words and not about that.
pub(super) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[gpui_kit::test]
fn copy_of_an_answer_with_a_code_span_and_a_link_puts_the_visible_words_on_the_clipboard(cx: &mut TestAppContext) {
    let (held, copied) = selected_and_copied(cx, "Run `cargo check`, read [the guide](https://example.com/guide), then `cargo test`.");
    assert_eq!(one_line(&copied), "Run cargo check, read the guide, then cargo test.", "the clipboard has the words that are on the screen, no backticks and no address");
    assert_eq!(held, copied, "the bar and the clipboard have the same words");
}

#[gpui_kit::test]
fn copy_of_an_answer_with_emphasis_an_escape_an_autolink_and_a_link_with_marks_in_it_puts_the_visible_words_on_the_clipboard(cx: &mut TestAppContext) {
    let markdown = "A **bold** and _soft_ word, \\*not stressed\\*, <https://example.com/x> and [a_b *c*](https://example.com/a_b?x=1&y=2) here.";
    let (_, copied) = selected_and_copied(cx, markdown);
    assert_eq!(one_line(&copied), "A bold and soft word, *not stressed*, https://example.com/x and a_b c here.");
}
