//! The note of a change of a setting is an EVENT of the Thread (the owner's A933b, his shot of the strip under an answer: `Thinking set to Default.` was a grey sentence among the words
//! of the Thread, and the Thread's events are lines that say what happened and stand a little apart): a hairline, its words centred, a hairline, and the words are the short ones the
//! window draws for it (`Thinking: Default`, no `set to`, no full stop). The note keeps its whole words in the Thread's log; only what is drawn is short. Every other note, a failure
//! and a quiet word of an agent among them, keeps the grey line that it had. Read by the boxes the window names; no agent runs.

use super::*;
use crate::chat::Item;
use crate::chat::setting_notes::{WHAT_THINKING, set_words};

fn note(text: &str, bad: bool) -> Event {
    Event::Note { text: text.into(), bad }
}

/// How wide some words are in the small size of the Thread's notes, in the window's own font.
fn measured(window: &Window, words: &str) -> f32 {
    let run = window.text_style().to_run(words.len());
    f32::from(window.text_system().shape_line(SharedString::from(words.to_string()), px(THREAD_META), &[run], None).width)
}

#[gpui_kit::test]
fn the_note_of_a_change_of_a_setting_is_its_short_words_centred_between_two_hairlines_and_no_other_note_is(cx: &mut TestAppContext) {
    let change = set_words(WHAT_THINKING, "Default");
    let quiet = "The agent said a quiet thing beside its answer.";
    let failure = "effort did not change to high: the provider said no";
    let said = vec![
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        note(&change, false),
        note(quiet, false),
        note(failure, true),
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let at = |words: &str| {
            let log = terminal.read(cx).chat().expect("a conversation");
            log.items.iter().position(|item| matches!(item, Item::Note { text, .. } if text == words)).unwrap_or_else(|| panic!("the Thread keeps the note {words:?}: {:?}", log.describe()))
        };
        let (change_at, quiet_at, failure_at) = (at(&change), at(quiet), at(failure));
        let boxes = drawn_boxes(window, cx);
        let names = names_with(&boxes, "chat-note");
        // The change of a setting: the line, its words in the middle of it and short, and the Thread's own words are whole.
        let rule = *boxes.get(&format!("chat-note-rule-{change_at}")).unwrap_or_else(|| panic!("the change of a setting is an event line: {names:?}"));
        let words = boxes[&format!("chat-note-{change_at}")];
        let (short, long) = (measured(window, "Thinking: Default") + 12.0, measured(window, &change) + 12.0);
        assert!(words.2 >= short - 1.0 && words.2 < long - 1.0, "the words are `Thinking: Default`, not the sentence: {} wide, the short ones are {short}, the sentence {long}", words.2);
        assert!(((words.0 + words.2 / 2.0) - (rule.0 + rule.2 / 2.0)).abs() <= 1.0, "the words stand in the middle of the line: {words:?} {rule:?}");
        assert!(words.2 + 24.0 < rule.2 && rule.3 <= 24.0, "a hairline at each side of the words, in one line: {words:?} {rule:?}");
        // The notes that are not a change keep the grey line, as wide as the column.
        for (what, ix) in [("a quiet word of an agent", quiet_at), ("a failure", failure_at)] {
            assert!(!boxes.contains_key(&format!("chat-note-rule-{ix}")), "{what} is no event: {names:?}");
            let line = boxes[&format!("chat-note-{ix}")];
            assert!(line.2 > words.2 * 3.0 && (line.0 - rule.0).abs() <= 1.0, "{what} is the grey line at the edge of the column: {line:?} {rule:?}");
        }
    })
    .unwrap();
}
