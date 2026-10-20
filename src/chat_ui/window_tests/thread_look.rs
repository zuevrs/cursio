//! The Thread as Cursor draws it (2026-10-20, `fix7_thread_look`, options A of `.par/ref/design5_thread_look/`), in a window: the New line, a
//! failure that is not red, plain commands, and the room between rows. What has no window is `tests/thread_look.rs`.

use super::*;
use crate::chat::How;

/// Eight turns at rest, so that the list is long enough for the reader to be above its end.
fn history() -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..8 {
        said.push(Event::User { text: format!("Loaded turn {n}"), queued: false, files: Vec::new() });
        said.push(Event::Started);
        said.push(Event::Said { text: format!("History paragraph {n}: {}", "word ".repeat(24)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

#[gpui_kit::test]
fn the_new_line_is_a_rule_with_its_word_in_the_middle_and_is_twenty_eight_points_high(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, history());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(640.0)));
        window.render_frame(cx);
        // The reader is above the end while a turn arrives, and then reads down to it: the New line stays over the turn that came.
        let list = view.read(cx).list.clone();
        list.update(cx, |list, cx| list.scroll_to_item(6, cx));
        window.render_frame(cx);
        window.render_frame(cx);
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::Started,
                    Event::Said { text: "An answer that came while the reader was above.".into(), fresh: true },
                    Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
                ],
                cx,
            );
        });
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        list.update(cx, |list, cx| list.scroll_to_end(cx));
        window.render_frame(cx);
        let boxes = frames_of(window, cx);
        let line = boxes.get("chat-new-line").copied().expect("the New line is drawn");
        let word = boxes.get("chat-new-line-word").copied().expect("its word is drawn");
        assert!((line.3 - 28.0).abs() <= 1.0, "the line is 28 points high as it was: {line:?}");
        // Cursor's: the word stands in the middle of a rule that runs to both edges of the column, not at the start of it.
        let (middle, word_middle) = (line.0 + line.2 / 2.0, word.0 + word.2 / 2.0);
        assert!((middle - word_middle).abs() <= 1.0, "the word is in the middle of the line: line {line:?}, word {word:?}");
        assert!(word.2 < line.2 / 4.0, "and the rule is what is long: line {line:?}, word {word:?}");
        assert!(word.1 >= line.1 && word.1 + word.3 <= line.1 + line.3, "the word is inside the line's height: line {line:?}, word {word:?}");
    })
    .unwrap();
}
