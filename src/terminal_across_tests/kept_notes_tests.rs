//! The window's own notes of a Thread (`Model set to Alpha.`) are filed with its session and come back in a pane that is made again (`b987`), whichever way the new
//! pane is told the session: attached to the program that is still there (`Reset`, the `Hello`, then all the rows), or going back to the session in a program of its own
//! (a preview, the rows as the agent tells them, and the ready `Hello` after them). The files are in a folder of each test's own.

use super::*;
use crate::chat::kept_notes;
use crate::chat::setting_notes::{Called, WHAT_MODEL, WHAT_THINKING};
use crate::chat::PreviewRow;

/// The window changes a setting that the Thread says in a quiet line, as a press in the menu of its chip does (`Terminal::chat_note_setting`).
fn changes(cx: &mut TestAppContext, terminal: &Entity<Terminal>, id: &str, value: &str, what: &'static str, title: &str) {
    let called = Called { what, title: title.to_string() };
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.chat_note_setting(id, value, &called, None, true, cx)));
}

/// The words of the rows that have words, in order.
fn words_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    texts_of(cx, terminal).into_iter().map(|(_, text)| text).collect()
}

/// A Thread of three messages in which the window made two quiet lines: the model before the first message, and how much it thinks after the second turn.
fn three_messages(cx: &mut TestAppContext, id: u32, session: &str) -> (Session, Entity<Terminal>) {
    let (connection, terminal) = pane(id, cx);
    hear(cx, &terminal, &up("Beta", session));
    changes(cx, &terminal, "model", "alpha", WHAT_MODEL, "Alpha");
    hear(cx, &terminal, &[user("one"), said("A1"), done(), user("two"), said("A2"), done()]);
    changes(cx, &terminal, "effort", "low", WHAT_THINKING, "Low");
    hear(cx, &terminal, &[user("three"), said("A3"), done()]);
    (connection, terminal)
}

const WORDS: [&str; 8] = ["Model set to Alpha.", "one", "A1", "two", "A2", "Thinking set to Low.", "three", "A3"];

fn both_notes() -> Vec<(usize, String)> {
    vec![(0, "Model set to Alpha.".to_string()), (2, "Thinking set to Low.".to_string())]
}

#[gpui_kit::test]
fn the_notes_of_a_thread_are_filed_and_come_back_in_a_window_that_attaches_to_the_program_again(cx: &mut TestAppContext) {
    let _folder = crate::testkit::chat::kept_notes::use_test_dir("pane-attach");
    let (_one, first) = three_messages(cx, 7600, "kn-attach");
    assert_eq!(words_of(cx, &first), WORDS);
    assert_eq!(kept_notes::load("kn-attach"), Some(both_notes()), "each note is filed as it is put, with the messages that stood before it");

    // The window is closed and opened again: a new pane is told `Reset`, the `Hello` of the program that is still there, and then every row, footers and all.
    let (_two, again) = pane(7601, cx);
    hear(cx, &again, &[Event::Reset]);
    hear(cx, &again, &up("Beta", "kn-attach"));
    hear(cx, &again, &[user("one"), said("A1"), done(), user("two"), said("A2"), done(), user("three"), said("A3"), done()]);
    assert_eq!(words_of(cx, &again), WORDS, "every line is where it stood");
    assert_eq!(kept_notes::load("kn-attach"), Some(both_notes()), "and the replay on its way did not write the file over with the notes that were not back yet");
}

#[gpui_kit::test]
fn the_notes_come_back_in_a_pane_that_goes_back_to_the_session_in_a_program_of_its_own_with_a_preview_or_without(cx: &mut TestAppContext) {
    let _folder = crate::testkit::chat::kept_notes::use_test_dir("pane-load");
    let (_one, _first) = three_messages(cx, 7610, "kn-load");
    for (round, with_preview) in [false, true].into_iter().enumerate() {
        let (_session, loaded) = pane(7611 + round as u32, cx);
        cx.update(|cx| loaded.update(cx, |terminal, _| terminal.resumes("kn-load".to_string())));
        if with_preview {
            let rows = ["one", "A1", "two", "A2", "three", "A3"].iter().enumerate().map(|(at, text)| PreviewRow { user: at % 2 == 0, text: text.to_string(), at: None }).collect();
            hear(cx, &loaded, &[Event::Preview { rows }]);
            assert_eq!(words_of(cx, &loaded), ["one", "A1", "two", "A2", "three", "A3"], "the preview shows what the file of the session says, and the notes wait");
        }
        // A program that goes back to a session tells its rows as the agent has them, with no footer, BEFORE the `Hello` that says it is ready.
        let [starting, ready] = up("Beta", "kn-load");
        hear(cx, &loaded, &[starting]);
        hear(cx, &loaded, &[user("one"), said("A1"), user("two"), said("A2"), user("three"), said("A3")]);
        hear(cx, &loaded, &[ready]);
        assert_eq!(words_of(cx, &loaded), WORDS, "the lines stand where they did (a preview: {with_preview})");
        assert_eq!(kept_notes::load("kn-load"), Some(both_notes()), "the file is as it was (a preview: {with_preview})");
    }
}

#[gpui_kit::test]
fn the_file_is_taken_away_when_the_last_note_is_taken_back(cx: &mut TestAppContext) {
    let _folder = crate::testkit::chat::kept_notes::use_test_dir("pane-away");
    let (_one, terminal) = pane(7620, cx);
    hear(cx, &terminal, &up("Beta", "kn-away"));
    assert_eq!(kept_notes::load("kn-away"), None, "a Thread with no note files none");
    // MENDED to the new fact by fix474: the presses here are presses of a chip, which write no line on a Thread that nobody has written to, so the Thread has its first message
    // before them, and the file says that one message stood before the line (it said none).
    hear(cx, &terminal, &[user("one")]);
    let alpha = Called { what: WHAT_MODEL, title: "Alpha".to_string() };
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.chat_note_setting("model", "alpha", &alpha, Some("beta"), false, cx)));
    assert_eq!(kept_notes::load("kn-away"), Some(vec![(1, "Model set to Alpha.".to_string())]));
    // The press that goes back to the value the run began with takes the line away (`setting_notes`), and a file that holds nothing is not kept.
    let beta = Called { what: WHAT_MODEL, title: "Beta".to_string() };
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.chat_note_setting("model", "beta", &beta, Some("alpha"), false, cx)));
    assert_eq!(words_of(cx, &terminal), ["one"], "only the message is left");
    assert_eq!(kept_notes::load("kn-away"), None);
    // The agent refuses a change that the line says was set: the line goes (the red note stands in its place), and the file does not keep it for a window that is opened later.
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.chat_note_setting("model", "alpha", &alpha, Some("beta"), false, cx)));
    assert_eq!(kept_notes::load("kn-away"), Some(vec![(1, "Model set to Alpha.".to_string())]));
    hear(cx, &terminal, &[Event::Note { text: "model did not change to alpha: it is not allowed".to_string(), bad: true }]);
    assert_eq!(words_of(cx, &terminal), ["one", "model did not change to alpha: it is not allowed"]);
    assert_eq!(kept_notes::load("kn-away"), None);
}

/// The agent's settings with `current` held for how much it thinks.
fn levels(current: &str) -> Event {
    let choices = [("low", "Low"), ("high", "High"), ("max", "Max")]
        .into_iter()
        .map(|(value, name)| crate::chat::Choose { value: value.to_string(), name: name.to_string(), note: String::new(), group: String::new() })
        .collect();
    let effort = crate::chat::Setting { id: "effort".to_string(), name: "Thinking".to_string(), category: "thought_level".to_string(), current: current.to_string(), choices, note: String::new() };
    Event::Settings { items: vec![effort] }
}

/// MENDED to the new fact (found red on main since `c05faea6a`): the line follows what the agent holds only in a Thread in which nobody has written (`ChatLog::hold_run_note`); from the first
/// message on the window says what the agent changed by itself in a line of its own and the note keeps what was said. So the scene is a Thread with no message, and the change is a typed
/// command (`answers`), the one thing that leaves a line there.
#[gpui_kit::test]
fn the_file_follows_a_line_whose_words_say_what_the_agent_holds_and_not_what_was_asked(cx: &mut TestAppContext) {
    let _folder = crate::testkit::chat::kept_notes::use_test_dir("pane-held");
    let (_one, terminal) = pane(7621, cx);
    hear(cx, &terminal, &up("Beta", "kn-held"));
    hear(cx, &terminal, &[levels("low")]);
    let max = Called { what: WHAT_THINKING, title: "Max".to_string() };
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.chat_note_setting("effort", "max", &max, Some("low"), true, cx)));
    assert_eq!(kept_notes::load("kn-held"), Some(vec![(0, "Thinking set to Max.".to_string())]));
    // The engine tells the level that was asked at once; the agent then holds another (its model goes no higher), and the window that is opened later must not read `Max` back.
    hear(cx, &terminal, &[levels("max")]);
    assert_eq!(kept_notes::load("kn-held"), Some(vec![(0, "Thinking set to Max.".to_string())]));
    hear(cx, &terminal, &[levels("high")]);
    assert_eq!(words_of(cx, &terminal), ["Thinking set to High."]);
    assert_eq!(kept_notes::load("kn-held"), Some(vec![(0, "Thinking set to High.".to_string())]), "the file says the words that the Thread has");
}
