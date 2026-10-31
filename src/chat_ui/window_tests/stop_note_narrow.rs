//! The note under a Stop that left a command running, in a narrow pane (b474, fix151). The line of a note is as long as the pane lets it be, and
//! what does not stand on it is behind `Details`. Claude Code's note began with a sentence of 47 letters, so at 410 points the line was cut at
//! "The command it moved to the background…" and the words that matter, that the command GOES ON, stood behind the button. The first sentence of
//! a note of this kind says that the command goes on, and is short enough for the narrowest panes that a Thread is drawn in; the rest of the
//! words (what to do about it) are behind `Details` whole.

use super::*;
use crate::chat::How;
use crate::vendors::{StoppedTurn, VendorId};

/// What the adapter of Claude Code says when it moved a command to the background, as far as its card reads it (`stop_leaves_command.rs`).
const MOVED: &str = "Command was moved to the background (ID: b5x7dnp52) so that a message that arrived while it was running can reach you; it was not interrupted.";

/// The words that the card of `id` says under a Stop that came while a command ran.
fn card_words(id: VendorId) -> String {
    let turn = StoppedTurn { command_ran: true, command_results: vec![MOVED] };
    id.spec().acp_quirks.stop_leaves_commands_note(&turn).expect("the card says it").to_string()
}

/// What a pane of `width` points shows of the note of `words`: the line, what is behind `Details` (none when nothing is), and whether the
/// window draws the button and one line high.
fn shown_at(cx: &mut TestAppContext, words: &str, width: f32) -> (String, Option<String>, bool) {
    let said = vec![
        Event::User { text: "wait for it".into(), queued: false, files: Vec::new() },
        Event::Note { text: words.into(), bad: false },
        Event::Said { text: "Stopped.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(900.0)));
        window.bounds_changed(cx);
        let drawn = frames_of(window, cx);
        let room = view.read(cx).note_room.get();
        assert!(room > 0.0 && room < width, "the list said how wide a line is: {room} in {width}");
        let look = super::super::notes::look_at(words, window, room);
        let one_line = drawn.get("chat-note-1").is_some_and(|row| row.3 <= 20.0);
        let button_drawn = drawn.contains_key("chat-note-more-1");
        assert_eq!(button_drawn, look.more.is_some(), "`Details` is drawn when there is more behind it, and not otherwise: {look:?}");
        (look.line, look.more, one_line)
    })
    .unwrap()
}

/// The agents that say it, and the words of each as the window says them.
fn agents() -> Vec<(&'static str, String)> {
    vec![("Claude Code", card_words(VendorId::Claude)), ("Codex", card_words(VendorId::Codex))]
}

#[gpui_kit::test]
fn the_line_of_the_note_under_a_stop_says_that_the_command_goes_on_at_410_and_at_300_points(cx: &mut TestAppContext) {
    // Every agent and every width is looked at before the test says what is wrong, so that one run says all of it.
    let mut wrong = Vec::new();
    for (who, words) in agents() {
        for width in [410.0, 300.0] {
            let (line, more, one_line) = shown_at(cx, &words, width);
            let at = format!("{who} at {width}");
            if !line.contains("goes on") {
                wrong.push(format!("{at}: the line does not say that the command goes on: {line:?} (the note is {words:?})"));
            }
            if line.ends_with('\u{2026}') {
                wrong.push(format!("{at}: the sentence is cut at a word: {line:?}"));
            }
            if !one_line {
                wrong.push(format!("{at}: the note is more than one line high"));
            }
            // Nothing that it says is lost: the words that are not on the line are behind `Details`, and the line and they are the note.
            match more {
                Some(rest) if words.starts_with(&line) && words.ends_with(rest.trim_start()) => {
                    if !(rest.contains("Ask ") && rest.contains("close this Thread")) {
                        wrong.push(format!("{at}: what to do about it is not under `Details`: {rest:?}"));
                    }
                }
                Some(rest) => wrong.push(format!("{at}: {line:?} and {rest:?} are not the words of {words:?}")),
                None => wrong.push(format!("{at}: what is not on the line is not behind `Details`")),
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[gpui_kit::test]
fn a_wide_pane_shows_the_whole_note_under_a_stop_with_no_details(cx: &mut TestAppContext) {
    // A pane that has room for the words stands them whole, as every note does (`thread_calm.rs`): 1000 points hold the longest of them.
    for (who, words) in agents() {
        let (line, more, one_line) = shown_at(cx, &words, 1000.0);
        assert_eq!(line, words, "{who}: the whole note is the line");
        assert_eq!(more, None, "{who}: and nothing is behind `Details`");
        assert!(one_line, "{who}");
    }
}
