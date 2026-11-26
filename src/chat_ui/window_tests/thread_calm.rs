//! What the Thread says about itself and stops: the quiet words of its footer (`No tools`, and `Undo off` until fix227 took its chip away) that used to be a row of the conversation, and the
//! one Stop (`chat-stop`) that was a black disc beside a pill that said `esc to stop`, and is the round button of Send with a square in it.

use super::*;
use crate::chat::{How, Quiet, QuietKey};

/// What the engine says when the folder is too big for undo to keep: one of the reasons of the table (`engine::keep::undo_state`).
fn undo_off() -> Quiet {
    Quiet {
        word: "Undo off".into(),
        reason: "This folder has more than 50000 files, which is too many for undo to keep.".into(),
        what_to_do: "Open the Thread in a smaller folder.".into(),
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

/// The boxes of a window by name, as `frames_of` has them: x, y, width, height.
type Drawn = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// What a window shows of a Thread: how many things its conversation holds, which rows of notes are drawn, the names drawn where the word of undo stood (the chip of the
/// row over the field, the parts of its card and the word under the field: none since fix227), and the lines that a script reads of it.
type Shown = (usize, Vec<String>, Vec<String>, Vec<String>);

/// What a window shows of a Thread whose Undo is off (`off`) or works.
fn what_the_window_shows(cx: &mut TestAppContext, off: bool) -> Shown {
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
            let word = boxes.keys().filter(|name| ["chat-foot-chip-undo", "chat-foot-card-undo", "chat-footer-undo"].iter().any(|place| name.starts_with(place))).cloned().collect();
            (log.items.len(), notes, word, log.describe())
        })
        .unwrap()
}

/// A thread that cannot keep the files for undo has no row of the conversation for it, the same rows as one whose Undo works, and its footer draws nothing for it either
/// (fix227, the owner's A612: mended to the new fact; it said the word, once, as the last chip of the row over the field): the engine still tells the word, which a script
/// reads in `describe`. (Before b770 the engine put a note into the conversation, the first row of every such thread.)
#[gpui_kit::test]
fn a_thread_that_cannot_keep_copies_of_the_files_has_no_note_row_and_no_word_in_its_footer_though_the_engine_tells_it(cx: &mut TestAppContext) {
    let (on_items, on_notes, on_word, on_lines) = what_the_window_shows(cx, false);
    let (off_items, off_notes, off_word, off_lines) = what_the_window_shows(cx, true);
    assert_eq!(off_items, on_items, "the conversation has the same things with Undo off as with Undo on: {off_lines:?} against {on_lines:?}");
    assert!(on_notes.is_empty() && off_notes.is_empty(), "no note row is drawn in either: {on_notes:?} {off_notes:?}");
    assert!(on_word.is_empty() && off_word.is_empty(), "the footer draws no word of undo, with Undo off or with it working: {on_word:?} {off_word:?}");
    assert!(off_lines.iter().any(|line| line == "quiet undo: Undo off"), "a script still reads the word that the engine told: {off_lines:?}");
    assert!(!on_lines.iter().any(|line| line.starts_with("quiet ")), "{on_lines:?}");
}

/// The word of undo is in neither the row over the field nor the foot row under it (fix227, the owner's A612: mended to the new fact; it was the last chip of the row from fix186 t4,
/// b770, and a chip of the strip, beside the Tools chip, before that): the foot row has the Tools chip and no word of undo, and there is no row, for the Thread has nothing else to
/// say there. (The test of the card that a press on the word opened went with the card.) Mended to the new fact (the Tools chip is a chip of the foot row, and no strip hangs under it):
/// the chip stood in a strip under the foot row.
#[gpui_kit::test]
fn the_word_of_what_is_off_is_in_neither_the_row_over_the_field_nor_the_foot_row_under_it(cx: &mut TestAppContext) {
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
            let (tools, line) = (boxes["chat-footer-tools"], boxes["chat-foot-line"]);
            assert!(tools.1 >= line.1 - 1.0 && tools.1 + tools.3 <= line.1 + line.3 + 1.0, "the foot row has the Tools chip: {tools:?} in {line:?}");
            assert!(!boxes.contains_key("chat-footer-bar"), "and no strip hangs under it: {:?}", names_with(&boxes, "chat-foot"));
            assert!(!boxes.contains_key("chat-footer-undo"), "and no word of undo: {:?}", boxes.keys().collect::<Vec<_>>());
            assert!(!boxes.contains_key("chat-foot-chip-undo") && !boxes.contains_key("chat-foot-row"), "no chip for it over the field, and no row, which it was the only chip of: {:?}", names_with(&boxes, "chat-foot"));
        })
        .unwrap();
}

// ---- the notes: what a thread has off is a word of the footer, what happened in it is one short line

use super::super::notes::{look_of, Look};

/// What the engine says of an agent that takes none of Cursio's tools (`session::tools_state`).
fn no_tools() -> Quiet {
    Quiet {
        word: "No tools".into(),
        reason: "Claude does not take tools from other programs, so this Thread has none of Cursio's.".into(),
        what_to_do: "Nothing to do: this is how this agent works.".into(),
        details: String::new(),
    }
}

/// Where a person reads one kind of note: as a row of the conversation (the line it shows, what is behind `Details`, and whether it is red,
/// which only a failure is), or as a word of the footer, and then there is no row, or not at all: the engine tells the word and nothing in the
/// window draws it (fix227: `Undo off`, which has no chip).
enum Place {
    Row(&'static str, Option<&'static str>, bool),
    Footer(QuietKey, &'static str),
    Unseen(QuietKey, &'static str),
}

fn note(text: &str, bad: bool) -> Event {
    Event::Note { text: text.into(), bad }
}

/// Every kind of note that a Thread has (the list is `notes_list.md` of the task `fix3_thread_calm`), as the window is told it, with
/// the place where it is read and the words that it shows there.
fn the_kinds_of_notes() -> Vec<(&'static str, Event, Place)> {
    // fix125: the note says it in plain words now (it said `native session fork` and `replaying the transcript`), as the engine says it.
    let fork = "Claude cannot fork a session. Cursio starts a new session with what was said before\u{2026}";
    vec![
        ("undo is off here", Event::Quiet { key: QuietKey::Undo, quiet: Some(undo_off()) }, Place::Unseen(QuietKey::Undo, "Undo off")),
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
        (
            "a fork was replayed",
            note(fork, false),
            Place::Row("Claude cannot fork a session.", Some("Cursio starts a new session with what was said before\u{2026}"), false),
        ),
        (
            "a stop that did not stop",
            note("Codex has not stopped. Your message stays in the queue and goes when the turn ends.", true),
            Place::Row("Codex has not stopped.", Some("Your message stays in the queue and goes when the turn ends."), true),
        ),
        ("a message that was not sent", note("not sent: too long", true), Place::Row("not sent: too long", None, true)),
        (
            "a folder that was removed under the thread",
            note(
                "The folder of this Thread is gone. Start a new Thread in the project to go on.\n~/work/task-7 is not there any more. Your message was not sent: it is back in the field.",
                true,
            ),
            Place::Row(
                "The folder of this Thread is gone.",
                Some("Start a new Thread in the project to go on.\n~/work/task-7 is not there any more. Your message was not sent: it is back in the field."),
                true,
            ),
        ),
        (
            "a turn whose way back was lost",
            note("This turn cannot be undone\nThe folder is too big for undo to keep.\nTo keep more, raise a key.", true),
            Place::Row("This turn cannot be undone", Some("The folder is too big for undo to keep.\nTo keep more, raise a key."), true),
        ),
    ]
}

/// A conversation of one turn with the event of a kind of note in it, in a pane that is 360 points wide (the narrowest that a Thread has).
fn one_kind_in_a_narrow_pane(cx: &mut TestAppContext, event: Event) -> (Drawn, Vec<String>) {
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
                // The words of the footer are chips of the foot row under the field (his A1109: they stood in a strip under that row; the word of undo was the last chip of the row over the field, fix186 t4,
                // until fix227).
                let name = super::super::view_strips::quiet_name(key);
                let chip = boxes.get(&name).unwrap_or_else(|| panic!("{kind}: the footer draws the word: {:?}", boxes.keys().collect::<Vec<_>>()));
                assert!(chip.1 > 0.0 && chip.0 + chip.2 <= 360.0 + 0.5, "{kind}: the word is inside the pane: {chip:?}");
            }
            // Mended to the new fact (fix227, the owner's A612): the engine tells the word of undo (a script reads it in `describe`) and nothing draws it.
            Place::Unseen(key, word) => {
                assert!(rows.is_empty() && drawn.is_empty(), "{kind}: a word that is not drawn has no row: {rows:?} {drawn:?}");
                let slug = format!("{key:?}").to_lowercase();
                assert!(lines.iter().any(|line| *line == format!("quiet {slug}: {word}")), "{kind}: the engine still tells the word `{word}`: {lines:?}");
                let places = ["chat-foot-chip-undo", "chat-foot-card-undo", "chat-footer-undo"];
                let said: Vec<&String> = boxes.keys().filter(|name| places.iter().any(|place| name.starts_with(place))).collect();
                assert!(said.is_empty(), "{kind}: nothing in the window is drawn for it: {said:?}");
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

/// A note is as long as the pane lets it be: what a child agent said in one sentence stands whole in a pane of 860 points, and in one of
/// 360 it is cut at a word with `Details` at the end of the line; in both the line is one line high, and Details has all of the words.
#[gpui_kit::test]
fn a_note_stands_whole_in_a_wide_pane_and_is_cut_behind_details_in_a_narrow_one(cx: &mut TestAppContext) {
    let said = "reviewer needs you: which of the three folders do you want the tests to run in first?";
    let events = vec![
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        note(said, false),
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let wide = frames_of(window, cx);
        assert!(view.read(cx).note_room.get() > 400.0, "the list said how wide it is: {}", view.read(cx).note_room.get());
        assert!(!wide.contains_key("chat-note-more-1"), "the whole sentence stands in a wide pane, and no `Details` is needed: {:?}", wide.keys().collect::<Vec<_>>());
        assert!(wide["chat-note-1"].3 <= 20.0, "on one line: {:?}", wide["chat-note-1"]);
        window.resize(gpui_kit::size(px(360.0), px(900.0)));
        window.bounds_changed(cx);
        let narrow = frames_of(window, cx);
        assert!(view.read(cx).note_room.get() < 340.0, "the list said how wide it is now: {}", view.read(cx).note_room.get());
        assert!(narrow.contains_key("chat-note-more-1"), "the sentence is longer than a line of a narrow pane: it is cut, with `Details`");
        assert!(narrow["chat-note-1"].3 <= 20.0, "and what stays is one line: {:?}", narrow["chat-note-1"]);
        click_on(window, cx, "chat-note-more-1");
        let open = frames_of(window, cx);
        assert!(open.contains_key("chat-note-1-more"), "and `Details` says it whole");
    })
    .unwrap();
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
        // What a script reads is the registry as the frames left it, with nothing wiped in between.
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(!boxes_drawn().contains_key("chat-note-1-more"), "and what was behind Details is no longer listed as drawn");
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

// ---- the one Stop

use super::super::view_draft::stop_words;

/// A turn that runs: his message, the start, and what the agent does.
fn a_turn_that_runs() -> Vec<Event> {
    vec![
        Event::User { text: "tidy the notes".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("thinking".into()), secs: 3 },
    ]
}

/// The window at `width`, drawn until it settles.
fn drawn_at_width(window: &mut Window, cx: &mut App, width: f32) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    window.resize(gpui_kit::size(px(width), px(760.0)));
    window.bounds_changed(cx);
    // The Stop that has just come in place of Send eases its size and its fill over `Dur::FAST`: the boxes are read when it has arrived, never in the middle of it
    // (the square stood a point off the middle of the button in two runs of three).
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    frames_of(window, cx)
}

/// Whether two boxes (x, y, width, height) are the same box, to half a point.
fn same_box(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    (a.0 - b.0).abs() <= 0.5 && (a.1 - b.1).abs() <= 0.5 && (a.2 - b.2).abs() <= 0.5 && (a.3 - b.3).abs() <= 0.5
}

/// The Stop of a turn that runs is the round button that Send is (the 28 points of the bar each way, in the middle of the row of the chips
/// beside it) with the stop square in the middle of it and no word; pressed it is the same button in the same place and of the same size,
/// its square under the name that says Stopping, and what goes with Stop is not drawn.
#[gpui_kit::test]
fn stop_is_the_round_button_of_send_with_the_square_and_no_word_and_stopping_is_that_button_again(cx: &mut TestAppContext) {
    // Mended with the Stop that lost its word: `Stop` and `Stopping\u{2026}` are what its tip says and what a screen reader is told, not a word drawn in it.
    assert_eq!((stop_words(false), stop_words(true)), ("Stop", "Stopping\u{2026}"));
    for width in [860.0f32, 360.0] {
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_turn_that_runs());
        cx.update_window(handle, |_, window, cx| {
            let running = drawn_at_width(window, cx, width);
            let names = || running.keys().filter(|name| name.starts_with("chat-s")).collect::<Vec<_>>();
            let (button, mark) = (running["chat-stop"], running["chat-stop-mark"]);
            assert!(!running.contains_key("chat-send") && !running.contains_key("chat-stopping-mark"), "at {width}: the button is Stop, not Send, and has not been pressed: {:?}", names());
            // Mended with the Stop that lost its word: the pill had `chat-stop-word` (and `chat-stopping-word` once pressed); neither is drawn now.
            assert!(!running.keys().any(|name| name.starts_with("chat-stop") && name.ends_with("-word")), "at {width}: no word of the Stop is drawn: {:?}", names());
            // Mended with the Stop that is the round button of Send: the pill was at least 72 wide with the word after the square; the button is
            // as wide as it is high and the square is in the middle of it.
            assert!((button.2 - slots::HEIGHT).abs() <= 0.5 && (button.3 - slots::HEIGHT).abs() <= 0.5, "at {width}: the button is round, the {} of the bar each way: {button:?}", slots::HEIGHT);
            assert!((mark.2 - crate::controls::ICON_LARGE).abs() <= 0.5 && (mark.3 - crate::controls::ICON_LARGE).abs() <= 0.5, "at {width}: the square is the one of the stop (a slot of {} with 10 drawn in it): {mark:?}", crate::controls::ICON_LARGE);
            assert!(((mark.0 + mark.2 / 2.0) - (button.0 + button.2 / 2.0)).abs() <= 0.5 && ((mark.1 + mark.3 / 2.0) - (button.1 + button.3 / 2.0)).abs() <= 0.5, "at {width}: the square is in the middle of the button: {mark:?} in {button:?}");
            assert!(button.3 >= crate::controls::HIT && button.2 >= crate::controls::HIT, "at {width}: a hand finds at least {} points each way: {button:?}", crate::controls::HIT);
            let (model, attach) = (running["chat-setting-model"], running.get("chat-attach").copied().unwrap_or(running["chat-setting-model"]));
            assert!((button.3 - model.3).abs() <= 0.5 && (button.3 - attach.3).abs() <= 0.5, "at {width}: as high as the chips beside it: {button:?} {model:?} {attach:?}");
            // Mended for the foot row (the owner's A868 to A874): the chips are under the card, not beside the button, so the button is in the middle of the card's row, which is the
            // whole card while the card is the one row (at 860 and at 360 it is).
            let card = running["chat-field"];
            assert!(button.1 + button.3 / 2.0 > 0.0 && (button.1 + button.3 / 2.0 - (card.1 + card.3 / 2.0)).abs() <= 0.5, "at {width}: in the middle of the card's row: {button:?} {card:?}");

            click_on(window, cx, "chat-stop");
            let stopping = frames_of(window, cx);
            // Mended with the Stop that lost its word: the word `Stopping` is gone, and the square that the button keeps says it in its name.
            assert!(stopping.contains_key("chat-stopping-mark"), "at {width}: from a press the square is the one of Stopping: {:?}", stopping.keys().filter(|name| name.starts_with("chat-s")).collect::<Vec<_>>());
            assert!(!stopping.contains_key("chat-stop-mark"), "at {width}: and the square of Stop is not drawn");
            // What a script reads is the registry as the frames left it, with nothing wiped in between: Stop's square is not in it.
            window.render_frame(cx);
            window.render_frame(cx);
            let listed = boxes_drawn();
            assert!(!listed.contains_key("chat-stop-mark") && listed.contains_key("chat-stopping-mark"), "at {width}: the list of what is drawn says Stopping and not Stop: {:?}", listed.keys().filter(|name| name.starts_with("chat-s")).collect::<Vec<_>>());
            // Mended with the Stop that is a round button: the pill was held to its x, width and height; the button and its square keep all four numbers.
            let (after, mark_after) = (stopping["chat-stop"], stopping["chat-stopping-mark"]);
            assert!(same_box(after, button), "at {width}: the button does not move or change its size when it is pressed: {button:?} then {after:?}");
            assert!(same_box(mark_after, mark), "at {width}: nor does its square: {mark:?} then {mark_after:?}");
        })
        .unwrap();
    }
}

/// Send and Stop are one button: the box of Send (quiet, with nothing to send), the box of Stop when a turn begins and the box of Send when it
/// is over are the same box, and the bar holds the same controls, each where it was, at 860 points and at 360 (where the pill, at least 72 wide,
/// pushed chips behind the overflow when a turn began, and the bar was drawn again).
#[gpui_kit::test]
fn send_and_stop_are_one_button_in_one_place_and_the_bar_is_the_same_with_each(cx: &mut TestAppContext) {
    // What the bar holds, with the one button named for what it is now: `chat-stop` is `chat-voice` in the lists that are compared. (Mended to the new fact, the owner's A959, P2: with nothing
    // written the round button that is Send's, and then Stop's, is the microphone, and the bare microphone is not drawn beside Stop either, so that the bar is the same with each.)
    let bar = |boxes: &Drawn| -> Drawn {
        let names = bar_names(boxes);
        boxes.iter().filter(|(name, _)| names.contains(name)).map(|(name, at)| (name.replace("chat-stop", "chat-voice"), *at)).collect()
    };
    for width in [860.0f32, 360.0] {
        let (_guard, handle, terminal, _view) = chat_window(cx, true, a_turn());
        cx.update_window(handle, |_, window, cx| {
            let idle = drawn_at_width(window, cx, width);
            let send = idle["chat-voice"];
            let begins = [Event::User { text: "again".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: Some("thinking".into()), secs: 1 }];
            terminal.update(cx, |terminal, cx| terminal.hears(&begins, cx));
            let running = frames_of(window, cx);
            let stop = running["chat-stop"];
            assert!(same_box(send, stop), "at {width}: Send becomes Stop in the same place and of the same size: {send:?} then {stop:?}");
            let (before, during) = (bar(&idle), bar(&running));
            assert_eq!(before.keys().collect::<Vec<_>>(), during.keys().collect::<Vec<_>>(), "at {width}: the bar holds the same controls when a turn begins");
            for (name, was) in &before {
                assert!(same_box(*was, during[name]), "at {width}: {name} stays where it was when the turn begins: {was:?} then {:?}", during[name]);
            }
            let over = [Event::Done { how: How::Fine, words: "done".into(), secs: 3 }];
            terminal.update(cx, |terminal, cx| terminal.hears(&over, cx));
            let after = frames_of(window, cx);
            assert!(same_box(after["chat-voice"], send), "at {width}: and the round button is back in the same place when it is over: {send:?} then {:?}", after["chat-voice"]);
        })
        .unwrap();
    }
}

/// A press on Stop is what Escape is: the program of the thread is told to cancel, and only that.
#[gpui_kit::test]
fn a_press_on_stop_cancels_as_escape_does(cx: &mut TestAppContext) {
    let escape = {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_runs());
        cx.update_window(handle, |_, window, cx| {
            let _ = drawn_boxes(window, cx);
            forget_told();
            view.update(cx, |view, cx| window.focus(&view.focus, cx));
            window.press("escape", cx);
            said_so()
        })
        .unwrap()
    };
    let press = {
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_turn_that_runs());
        cx.update_window(handle, |_, window, cx| {
            let _ = drawn_boxes(window, cx);
            forget_told();
            click_on(window, cx, "chat-stop");
            said_so()
        })
        .unwrap()
    };
    assert_eq!(escape, vec![crate::chat::Input::Cancel], "Escape cancels the turn");
    assert_eq!(press, escape, "and so does a press on Stop");
}

/// While the stop is on its way a second press sends nothing; the turn ends and the next one has its Stop again.
#[gpui_kit::test]
fn a_second_press_on_stopping_sends_nothing_and_the_next_turn_has_its_stop_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = chat_window(cx, true, a_turn_that_runs());
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_boxes(window, cx);
        forget_told();
        click_on(window, cx, "chat-stop");
        click_on(window, cx, "chat-stop");
        click_on(window, cx, "chat-stop");
        assert_eq!(said_so(), vec![crate::chat::Input::Cancel], "three presses are one stop");
        // Mended with the Stop that lost its word: Stopping is told by the name of the square (`chat-stopping-mark`), not by a word.
        assert!(frames_of(window, cx).contains_key("chat-stopping-mark"));
        // The turn is over: the round button is back (the field is empty, so it is the microphone in Send's place, the owner's A959, P2), and nothing says Stopping.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Done { how: How::Stopped, words: "stopped".into(), secs: 4 }], cx));
        let over = frames_of(window, cx);
        assert!(over.contains_key("chat-voice") && !over.contains_key("chat-stop") && !over.contains_key("chat-stopping-mark"), "{:?}", over.keys().filter(|name| name.starts_with("chat-s")).collect::<Vec<_>>());
        // The next turn is not one that is being stopped: its button is Stop (the square of Stop, and not the one of Stopping).
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::User { text: "again".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: Some("thinking".into()), secs: 1 }], cx)
        });
        let next = frames_of(window, cx);
        // Mended with the Stop that lost its word: it was `chat-stop-word` and not `chat-stopping-word`.
        assert!(next.contains_key("chat-stop-mark") && !next.contains_key("chat-stopping-mark"), "{:?}", next.keys().filter(|name| name.starts_with("chat-s")).collect::<Vec<_>>());
        forget_told();
        click_on(window, cx, "chat-stop");
        assert_eq!(said_so(), vec![crate::chat::Input::Cancel], "and it can be pressed once more");
    })
    .unwrap();
}

/// A stop that the agent says it is doing (another window pressed, or the key did) is Stopping here too, with no press of this window.
#[gpui_kit::test]
fn a_stop_that_the_agent_says_it_is_doing_reads_stopping_with_no_press_here(cx: &mut TestAppContext) {
    let mut said = a_turn_that_runs();
    said.push(Event::Working { doing: Some(crate::chat::CANCELLING.into()), secs: 4 });
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_boxes(window, cx);
        // Mended with the Stop that lost its word: it was `chat-stopping-word` and not `chat-stop-word`.
        assert!(boxes.contains_key("chat-stopping-mark") && !boxes.contains_key("chat-stop-mark"), "{:?}", boxes.keys().filter(|name| name.starts_with("chat-s")).collect::<Vec<_>>());
        forget_told();
        click_on(window, cx, "chat-stop");
        assert!(said_so().is_empty(), "a press says nothing: {:?}", said_so());
    })
    .unwrap();
}

/// What the pill on the edge of the field says is what goes on and for how long: the time is its last word, and the way to stop is not in it.
#[gpui_kit::test]
fn the_working_pill_does_not_say_esc_to_stop(cx: &mut TestAppContext) {
    // The pill is drawn where the line under the last row does not say the work (A933a): while the agent waits for its provider.
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, super::pill_goes::with_the_pill(a_turn_that_runs()));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_boxes(window, cx);
        let (pill, time) = (boxes["chat-edge"], boxes["chat-edge-time"]);
        assert!(pill.0 + pill.2 <= time.0 + time.2 + S3 + 1.0, "nothing is said after the time: the pill ends {} after it ({pill:?} {time:?})", pill.0 + pill.2 - (time.0 + time.2));
        assert!(boxes.contains_key("chat-stop"), "the way to stop it is the button");
    })
    .unwrap();
    for source in [include_str!("../view_strips.rs"), include_str!("../render.rs"), include_str!("../cursor.rs")] {
        assert!(!source.to_lowercase().contains("esc to stop"), "no place of the window tells the keys of the stop in a line of words");
    }
}
