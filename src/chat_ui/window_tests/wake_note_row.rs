//! The note that says what a helper became (`manager::wake_note`), as the row of the Thread shows it. A helper's answer has lines, and the first of them
//! is a short sentence as often as not: the row showed `omp is done: “Who I am.` with the mark that closes the quotation behind `Details`, and `Details`
//! at the far edge of the pane, away from the words that it opens. The note's own text is tested beside it (`manager.rs`); the row's cut is
//! `notes::look_in`.

use super::super::notes::{Look, look_at};
use super::*;
use crate::chat::How;

/// What a helper that finished said: a short sentence, and more lines after it.
const SAID: &str = "Who I am.\nI am omp, a coding agent that works in a folder, reads what is in it and answers.\nI have no more to say about it today, and a few words more to be long.";

fn the_note() -> String {
    crate::manager::wake_note("omp", crate::wire::AgentState::Done, Some(SAID)).expect("a note")
}

/// The Thread that the row stands in: his message, the note (item 1), the answer.
fn thread() -> Vec<Event> {
    vec![
        Event::User { text: "who are you".into(), queued: false, files: Vec::new() },
        Event::Note { text: the_note(), bad: false },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

#[test]
fn the_note_is_one_line_with_its_quotation_shut() {
    let note = the_note();
    assert_eq!(note, "omp is done: \u{201c}Who I am. I am omp, a coding agent that works in a folder, reads what is in it and answers. I have no more to say about it today, and a few words more to be long.\u{201d}");
    assert!(!note.contains('\n'));
}

#[gpui_kit::test]
fn a_cut_inside_the_quotation_of_a_wake_note_shuts_it_and_details_stands_right_after_the_words(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread());
    for width in [360.0f32, 520.0, 720.0, 1200.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(900.0)));
            window.bounds_changed(cx);
            let boxes = frames_of(window, cx);
            let room = view.read(cx).note_room.get();
            assert!(room > 200.0, "the list said how wide it is at {width}: {room}");
            // The first sentence is what stands on the line, and the quotation that it is in is shut after it; behind Details is the whole note.
            let look = look_at(&the_note(), window, room);
            assert_eq!(look, Look { line: "omp is done: \u{201c}Who I am.\u{201d}".to_string(), more: Some(the_note()) }, "at {width}");
            let (line, button) = (boxes["chat-note-1"], boxes["chat-note-more-1"]);
            assert!(line.3 <= 20.0, "{width}: the note is one line high: {line:?}");
            // `Details` is one gap after the box of the words, which is as wide as they are and a little more (the slack that a line is cut with): it is not at the far edge
            // of the pane, which a cell that took all of the room put it at, in the 1200-point pane some 700 points from the words.
            assert!((button.0 - (line.0 + line.2) - S2).abs() <= 0.5, "{width}: Details follows the words by the gap of the row: {line:?} {button:?}");
            assert!(line.2 <= 260.0, "{width}: the box of the words is as wide as the 25 letters of them (and the slack), not as wide as the pane: {line:?}");
            assert!(button.0 + button.2 - line.0 <= 330.0, "{width}: and Details is near them: {button:?} {line:?}");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_cut_by_the_width_of_the_pane_shuts_the_quotation_too(cx: &mut TestAppContext) {
    // No sentence ends in the first line, so the line is cut at a word where the pane's width ends.
    let said = format!("{} and no more", "a long run of words that never stops for a full stop ".repeat(6));
    let note = crate::manager::wake_note("omp", crate::wire::AgentState::Done, Some(&said)).expect("a note");
    let events = vec![
        Event::User { text: "who are you".into(), queued: false, files: Vec::new() },
        Event::Note { text: note.clone(), bad: false },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    for width in [360.0f32, 520.0, 720.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(900.0)));
            window.bounds_changed(cx);
            let boxes = frames_of(window, cx);
            let look = look_at(&note, window, view.read(cx).note_room.get());
            assert!(look.line.starts_with("omp is done: \u{201c}a long run") && look.line.ends_with("\u{2026}\u{201d}"), "{width}: the cut ends in the mark of the cut and the closing quote: {}", look.line);
            assert_eq!(look.line.matches('\u{201c}').count(), look.line.matches('\u{201d}').count(), "{width}: every quotation is shut: {}", look.line);
            assert_eq!(look.more.as_deref(), Some(note.as_str()), "{width}: Details has the whole note");
            assert!(boxes["chat-note-1"].3 <= 20.0, "{width}: and the line is one line: {:?}", boxes["chat-note-1"]);
            let (line, button) = (boxes["chat-note-1"], boxes["chat-note-more-1"]);
            assert!((button.0 - (line.0 + line.2) - S2).abs() <= 0.5, "{width}: Details follows the words: {line:?} {button:?}");
        })
        .unwrap();
    }
}
