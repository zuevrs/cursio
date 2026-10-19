//! What the Thread says about itself and stops: the quiet words of its footer (`Undo off`) that used to be a row of the conversation, and the
//! one Stop (`chat-stop`) that was a black disc beside a pill that said `esc to stop`.

use super::*;
use crate::chat::{How, Quiet, QuietKey};

/// What the engine says when the folder is too big for undo to keep: one of the reasons of the table (`engine::keep::undo_state`).
fn undo_off() -> Quiet {
    Quiet {
        word: "Undo off".into(),
        reason: "This folder has more than 50000 files, which is too many for undo to keep.".into(),
        what_to_do: "Open the thread in a smaller folder.".into(),
        details: "To keep more, raise checkpoints_max_files in the config file.".into(),
    }
}

/// One turn of a conversation, with no line of the files it changed.
fn a_turn() -> Vec<Event> {
    vec![
        Event::User { text: "tidy the notes".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done, nothing was left over.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// What a window shows of a Thread whose Undo is off (`off`) or works: how many things its conversation holds, which rows of notes are
/// drawn, the box of the footer's word, the lines that a script reads of it, and the height of the strip under the field.
fn what_the_window_shows(cx: &mut TestAppContext, off: bool) -> (usize, Vec<String>, Option<(f32, f32, f32, f32)>, Vec<String>) {
    let mut said = a_turn();
    if off {
        said.insert(0, Event::Quiet { key: QuietKey::Undo, quiet: Some(undo_off()) });
    }
    let (_guard, handle, terminal, _view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, window, cx| {
            let boxes = drawn_boxes(window, cx);
            let log = terminal.read(cx).chat().expect("a conversation");
            let notes = boxes.keys().filter(|name| name.starts_with("chat-note-")).cloned().collect();
            (log.items.len(), notes, boxes.get("chat-footer-undo").copied(), log.describe())
        })
        .unwrap()
}

/// A thread that cannot keep the files for undo says so in its footer, once, and its conversation has no row for it: the same rows as one
/// whose Undo works. (Before, the engine put a note into the conversation, the first row of every such thread.)
#[gpui_kit::test]
fn a_thread_that_cannot_keep_copies_of_the_files_has_no_note_row_and_says_undo_off_in_its_footer(cx: &mut TestAppContext) {
    let (on_items, on_notes, on_word, on_lines) = what_the_window_shows(cx, false);
    let (off_items, off_notes, off_word, off_lines) = what_the_window_shows(cx, true);
    assert_eq!(off_items, on_items, "the conversation has the same things with Undo off as with Undo on: {off_lines:?} against {on_lines:?}");
    assert!(on_notes.is_empty() && off_notes.is_empty(), "no note row is drawn in either: {on_notes:?} {off_notes:?}");
    assert!(on_word.is_none(), "a thread whose Undo works says nothing of it");
    let word = off_word.expect("the footer says the word");
    assert!(word.3 >= crate::controls::HIT, "a word that can be pressed is at least {} pt high: {word:?}", crate::controls::HIT);
    assert!(off_lines.iter().any(|line| line == "quiet undo: Undo off"), "a script reads the word: {off_lines:?}");
    assert!(!on_lines.iter().any(|line| line.starts_with("quiet ")), "{on_lines:?}");
}

/// The word is the footer's: a chip like the Tools chip beside it, as high as the others of the strip and in the same small ink.
#[gpui_kit::test]
fn the_word_of_what_is_off_is_as_high_as_the_chips_beside_it(cx: &mut TestAppContext) {
    let mut said = a_turn();
    said.insert(0, Event::Quiet { key: QuietKey::Undo, quiet: Some(undo_off()) });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.tools = Some("panes and tabs (read only)".into());
                cx.notify();
            });
            let boxes = drawn_boxes(window, cx);
            let (word, tools, bar) = (boxes["chat-footer-undo"], boxes["chat-footer-tools"], boxes["chat-footer-bar"]);
            assert!((word.3 - tools.3).abs() <= 1.0, "the same height as the Tools chip: {word:?} {tools:?}");
            assert!(word.0 > tools.0 + tools.2 - 1.0, "after the chips of what is on: {word:?} {tools:?}");
            assert!(word.1 >= bar.1 - 1.0 && word.1 + word.3 <= bar.1 + bar.3 + 1.0, "inside the strip: {word:?} {bar:?}");
        })
        .unwrap();
}

/// A press on the word opens a small card: why, what to do, and what the program said under a line that says `Details`.
#[gpui_kit::test]
fn a_press_on_undo_off_opens_a_card_that_says_why_and_what_to_do_and_keeps_the_programs_words_under_details(cx: &mut TestAppContext) {
    let mut said = a_turn();
    said.insert(0, Event::Quiet { key: QuietKey::Undo, quiet: Some(undo_off()) });
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, window, cx| {
            let boxes = drawn_boxes(window, cx);
            assert!(boxes.contains_key("chat-footer-undo"));
            assert!(!boxes.keys().any(|name| name.starts_with("chat-footer-undo-")), "the card is shut: {:?}", boxes.keys().collect::<Vec<_>>());
            click_on(window, cx, "chat-footer-undo");
            let boxes = drawn_boxes(window, cx);
            let (reason, todo, details) = (boxes["chat-footer-undo-reason"], boxes["chat-footer-undo-todo"], boxes["chat-footer-undo-details"]);
            assert!(reason.1 < todo.1 && todo.1 < details.1, "why, then what to do, then the details: {reason:?} {todo:?} {details:?}");
            assert!(reason.2 <= 300.0 && todo.2 <= 300.0, "a column that reads: {reason:?} {todo:?}");
        })
        .unwrap();
}

// ---- the notes: what a thread has off is a word of the footer, what happened in it is one short line

use super::super::notes::{look_of, Look};

/// What the engine says of an agent that takes none of Cursio's tools (`session::tools_state`).
fn no_tools() -> Quiet {
    Quiet {
        word: "No tools".into(),
        reason: "Claude does not take tools from other programs, so this thread has none of Cursio's.".into(),
        what_to_do: "Nothing to do: this is how this agent works.".into(),
        details: String::new(),
    }
}

/// Where a person reads one kind of note: as a row of the conversation (the line it shows, what is behind `Details`, and whether it is red,
/// which only a failure is), or as a word of the footer, and then there is no row.
enum Place {
    Row(&'static str, Option<&'static str>, bool),
    Footer(QuietKey, &'static str),
}

fn note(text: &str, bad: bool) -> Event {
    Event::Note { text: text.into(), bad }
}

/// Every kind of note that a Thread has (the list is `notes_list.md` of the worker `fix3_thread_calm`), as the window is told it, with
/// the place where it is read and the words that it shows there.
fn the_kinds_of_notes() -> Vec<(&'static str, Event, Place)> {
    let fork = "Claude does not support native session fork; replaying the transcript into a new session";
    vec![
        ("undo is off here", Event::Quiet { key: QuietKey::Undo, quiet: Some(undo_off()) }, Place::Footer(QuietKey::Undo, "Undo off")),
        ("the agent takes no tools", Event::Quiet { key: QuietKey::Tools, quiet: Some(no_tools()) }, Place::Footer(QuietKey::Tools, "No tools")),
        (
            "went back to before a message",
            note(crate::chat_restart::RESTART_NOTE, false),
            Place::Row("Went back to before this message.", Some("The agent was started again and told what was said before it"), false),
        ),
        ("a hand-off", note("Handed off to Codex", false), Place::Row("Handed off to Codex", None, false)),
        ("the context was compacted", note("compacted: 120k -> 20k", false), Place::Row("compacted: 120k -> 20k", None, false)),
        ("the agent opened a link", note("Open URL: https://example.dev/docs", false), Place::Row("Open URL: https://example.dev/docs", None, false)),
        ("a child agent finished", note("codex finished: \"Done 1\"", false), Place::Row("codex finished: \"Done 1\"", None, false)),
        ("a warning of the agent", note("Rate limit approaching", false), Place::Row("Rate limit approaching", None, false)),
        ("a fork was replayed", note(fork, false), Place::Row("Claude does not support native\u{2026}", Some(fork), false)),
        (
            "a stop that did not stop",
            note("Codex has not stopped. Your message stays in the queue and goes when the turn ends.", true),
            Place::Row("Codex has not stopped.", Some("Your message stays in the queue and goes when the turn ends."), true),
        ),
        ("a message that was not sent", note("not sent: too long", true), Place::Row("not sent: too long", None, true)),
        (
            "a turn whose way back was lost",
            note("This turn cannot be undone\nThe folder is too big for undo to keep.\nTo keep more, raise a key.", true),
            Place::Row("This turn cannot be undone", Some("The folder is too big for undo to keep.\nTo keep more, raise a key."), true),
        ),
    ]
}

/// A conversation of one turn with the event of a kind of note in it, in a pane that is 360 points wide (the narrowest that a Thread has).
fn one_kind_in_a_narrow_pane(cx: &mut TestAppContext, event: Event) -> (std::collections::BTreeMap<String, (f32, f32, f32, f32)>, Vec<String>) {
    let said = vec![
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        event,
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(360.0), px(900.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        (boxes, terminal.read(cx).chat().expect("a conversation").describe())
    })
    .unwrap()
}

/// The table of the notes: each kind is a word of the footer with no row, or a row of one short line (a line of the narrowest pane, grey
/// unless it is a failure) with the rest of what it said behind `Details`, and in both the words that the table says.
#[gpui_kit::test]
fn each_kind_of_note_is_a_word_of_the_footer_or_one_short_line_with_the_rest_behind_details(cx: &mut TestAppContext) {
    for (kind, event, place) in the_kinds_of_notes() {
        let text = match &event {
            Event::Note { text, .. } => Some(text.clone()),
            _ => None,
        };
        let (boxes, lines) = one_kind_in_a_narrow_pane(cx, event);
        let rows: Vec<&String> = lines.iter().filter(|line| line.starts_with("note")).collect();
        let drawn: Vec<&String> = boxes.keys().filter(|name| name.starts_with("chat-note-")).collect();
        match place {
            Place::Footer(key, word) => {
                assert!(rows.is_empty() && drawn.is_empty(), "{kind}: a word of the footer has no row: {rows:?} {drawn:?}");
                let slug = format!("{key:?}").to_lowercase();
                assert!(lines.iter().any(|line| *line == format!("quiet {slug}: {word}")), "{kind}: the word is `{word}`: {lines:?}");
                let chip = boxes.get(&super::super::view_strips::quiet_name(key)).unwrap_or_else(|| panic!("{kind}: the footer draws the word: {:?}", boxes.keys().collect::<Vec<_>>()));
                assert!(chip.1 > 0.0 && chip.0 + chip.2 <= 360.0 + 0.5, "{kind}: the word is inside the pane: {chip:?}");
            }
            Place::Row(line, more, bad) => {
                let text = text.expect("a row is a note");
                assert_eq!(look_of(&text), Look { line: line.to_string(), more: more.map(str::to_string) }, "{kind}: the words of the note");
                assert_eq!(rows.len(), 1, "{kind}: one row: {lines:?}");
                assert_eq!(rows[0].starts_with("note (bad)"), bad, "{kind}: red only for a failure: {}", rows[0]);
                let row = boxes.get("chat-note-1").copied().unwrap_or_else(|| panic!("{kind}: the note is drawn as the first thing after his message: {:?}", boxes.keys().collect::<Vec<_>>()));
                assert!(row.3 <= 20.0, "{kind}: the line of a note is one line high at 360 points ({} pt): {row:?}", row.3);
                assert!(row.0 + row.2 <= 360.0 + 0.5, "{kind}: and inside the pane: {row:?}");
                assert!(!boxes.contains_key("chat-note-1-more"), "{kind}: what is behind Details is shut");
                match (more, boxes.get("chat-note-more-1")) {
                    (None, None) => {}
                    (Some(_), Some(button)) => {
                        assert!(button.3 >= crate::controls::HIT && button.2 >= crate::controls::HIT, "{kind}: Details is at least {} pt each way: {button:?}", crate::controls::HIT);
                        assert!(button.0 >= row.0 + row.2 - 0.5 && button.0 + button.2 <= 360.0 + 0.5, "{kind}: Details is at the end of the line, inside the pane: {button:?} {row:?}");
                    }
                    (more, button) => panic!("{kind}: Details is there when there is more ({more:?}) and not otherwise: {button:?}"),
                }
            }
        }
    }
}

/// A press on `Details` opens what the note said besides under its line, a second press shuts it, and the line does not move.
#[gpui_kit::test]
fn a_press_on_details_opens_the_rest_of_a_note_under_its_line_and_a_second_press_shuts_it(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        note("This turn cannot be undone\nThe folder is too big for undo to keep.\nTo keep more, raise a key.", true),
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(360.0), px(900.0)));
        window.bounds_changed(cx);
        let shut = frames_of(window, cx);
        click_on(window, cx, "chat-note-more-1");
        let open = frames_of(window, cx);
        let (line, more) = (shut["chat-note-1"], open["chat-note-1-more"]);
        assert!((open["chat-note-1"].1 - line.1).abs() <= 0.5, "the line stays where it was: {line:?} {:?}", open["chat-note-1"]);
        assert!(more.1 >= line.1 + line.3 - 0.5, "the rest is under the line: {line:?} {more:?}");
        assert!(more.3 > line.3, "and says two lines: {more:?}");
        assert!(open["chat-said-2"].1 > shut["chat-said-2"].1, "the answer under it moved down to make room");
        click_on(window, cx, "chat-note-more-1");
        let again = frames_of(window, cx);
        assert!(!again.contains_key("chat-note-1-more"), "a second press shuts it");
        assert!((again["chat-said-2"].1 - shut["chat-said-2"].1).abs() <= 0.5, "and the answer is where it was");
    })
    .unwrap();
}

/// What the window says of what it did on request is a plain note, and what it could not do is red: the colour tells a failure.
#[gpui_kit::test]
fn a_note_of_what_the_window_did_on_request_is_grey_and_one_of_what_it_could_not_do_is_red(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, _view) = chat_window(cx, true, a_turn());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.note_plainly("Stopped subagent explore#sub-1", cx);
            terminal.note_plainly("Stopped subagent explore#sub-1", cx);
            terminal.note("not sent: too long", cx);
        });
        let lines = terminal.read(cx).chat().expect("a conversation").describe();
        let notes: Vec<&String> = lines.iter().filter(|line| line.starts_with("note")).collect();
        assert_eq!(notes.len(), 2, "said twice in a row it is one note: {lines:?}");
        assert!(notes[0].starts_with("note: Stopped subagent"), "grey: {}", notes[0]);
        assert!(notes[1].starts_with("note (bad): not sent"), "red: {}", notes[1]);
    });
}
