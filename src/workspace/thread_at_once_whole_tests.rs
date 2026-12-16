//! A Thread that comes back from the agent's own screen over a record that Cursio cannot read (`b2528`, his A1011c): Cursor Agent says what it has only when asked, so no file or database
//! of its is read for the rows of the Thread, and the Thread brings them from its own memory (`thread_at_once::keep_words`).
//!
//! Where the person sent nothing on that screen (no line went into the agent) those words ARE the session, so they stand at the first frame as the rows of a session that came back, and
//! the agent's replay adds what happened while away. They are not "old words": the Thread does not say, after a few seconds, that the agent is reading what was done on its screen,
//! because nothing was. Where a line was sent on the screen the words are older than the session and are marked as old words, as they always were (`thread_at_once_tail_tests`).
//!
//! The windows are those of `switch_unwritten_tests`: a Thread that is a stand-in, the screen that the test says is up, and the Thread that takes its place. Nothing is started.

use super::switch_unwritten_tests::{folder, let_card_in, scene, screen_is_up, session_of, with};
use super::thread_at_once::{keep_words, words_are_whole};
use super::thread_at_once_tests::{HERE, empty_window, new_tab};
use super::*;
use crate::chat;
use crate::sessions::Product;
use gpui_kit::TestAppContext;
use std::time::Duration;

const PANE: PaneId = 74;

/// What the Thread of a pane shows of its preview at its first frame: whether it stands, whether the words are old, and its rows as text.
type Shown = (bool, bool, Vec<String>);

fn shown_of(log: &chat::ChatLog) -> Shown {
    let rows = log.items.iter().filter_map(|item| match item {
        chat::Item::User { text, .. } => Some(format!("user: {text}")),
        chat::Item::Said(text) => Some(format!("agent: {text}")),
        _ => None,
    });
    (log.previewing(), log.preview_is_old(), rows.collect())
}

/// Cursor Agent's Thread says two things, goes to the agent's own screen (`Show Terminal`) and comes back (`Show Thread`); `sent_on_the_screen` is whether a line was sent into the agent
/// while its screen was up. What the Thread that took the place shows at its first frame.
fn round_trip(cx: &mut TestAppContext, name: &str, sent_on_the_screen: bool) -> Shown {
    let product = Product::Cursor;
    let dir = folder(name);
    let (root, session) = (dir.join("project"), session_of(product));
    let (_guard, handle, workspace) = scene(cx, PANE, product, &session, &root);
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&PANE].terminal.clone();
        let said = [
            chat::Event::User { text: "What changed?".into(), queued: false, files: Vec::new() },
            chat::Event::Said { text: "Two files.".into(), fresh: true },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&said, cx));
    });
    // Show Terminal: the Thread leaves its words with the session, and the screen comes up.
    let screen = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(PANE, None, false, window, cx);
        let screen = ws.tabs[0].focused;
        screen_is_up(ws, screen, product.key(), &root, cx);
        if sent_on_the_screen {
            // A line that the person typed on the agent's screen and sent: the agent's session has moved on from what the Thread said.
            ws.panes[&screen].terminal.read(cx).sent_for_test(Duration::ZERO);
        }
        let_card_in(ws, screen, Duration::from_millis(400));
        ws.watch_switch(screen, cx);
        ws.panes.get_mut(&screen).expect("the pane").switching = None;
        screen
    });
    assert_ne!(screen, PANE, "the pane is replaced by the one that opens the Terminal");
    // Show Thread: the Thread takes the place of the screen. What it shows is read at once, as the first frame reads it.
    let back = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(screen, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(back, screen, "the Thread takes the place of the screen");
    let shown = cx.update(|cx| shown_of(workspace.read(cx).panes[&back].terminal.read(cx).chat().expect("the Thread is there")));
    let _ = std::fs::remove_dir_all(&dir);
    shown
}

#[gpui_kit::test]
fn a_thread_that_comes_back_from_a_screen_nobody_used_shows_its_own_rows_at_the_first_frame_and_not_as_old_words(cx: &mut TestAppContext) {
    let (previewing, old, rows) = round_trip(cx, "whole-untouched", false);
    assert_eq!(rows, ["user: What changed?", "agent: Two files."], "the rows of the Thread, from its own memory, at the first frame");
    assert!(previewing, "they stand as the rows of the session that came back, until the agent's replay takes their place");
    assert!(!old, "the screen sent nothing, so the words are the whole session: no old words, and no line that says the agent is reading what was done on its screen");
}

#[gpui_kit::test]
fn a_screen_that_sent_a_line_gives_the_rows_back_as_old_words_as_it_did(cx: &mut TestAppContext) {
    let (previewing, old, rows) = round_trip(cx, "whole-touched", true);
    assert_eq!(rows, ["user: What changed?", "agent: Two files."], "the Thread's own words are still what stands at the first frame");
    assert!(previewing && old, "but a line was sent on the screen, so they are old words and the agent is reading what was done there");
}

#[gpui_kit::test]
fn words_that_are_the_whole_session_are_shown_as_its_rows_and_taken_once(cx: &mut TestAppContext) {
    let root = folder("whole-taken");
    let blank = empty_window(cx);
    let rows = |text: &str, user: bool| chat::PreviewRow { user, text: text.into(), at: None };
    keep_words(HERE, "cur-whole-1", PaneId::MAX, vec![rows("What changed?", true), rows("Two files.", false)]);
    words_are_whole(HERE, "cur-whole-1", PaneId::MAX);
    // A session that kept nothing is not made one by being called whole.
    words_are_whole(HERE, "cur-whole-none", PaneId::MAX);
    let line = |session: &str| format!("\"$CURSIO_BIN\" acp --name \"{}\" --resume {session} -- /bin/sh\r", Product::Cursor.name());
    let pane = new_tab(cx, &blank, &root, &line("cur-whole-1"));
    let other = new_tab(cx, &blank, &root, &line("cur-whole-none"));
    let (first, none, again) = with(cx, blank.1, &blank.2, |ws, _, cx| {
        let first = shown_of(ws.panes[&pane].terminal.read(cx).chat().expect("the Thread is there"));
        let none = shown_of(ws.panes[&other].terminal.read(cx).chat().expect("the Thread is there"));
        (first, none, super::thread_at_once::take_words(HERE, "cur-whole-1", PaneId::MAX))
    });
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(first, (true, false, vec!["user: What changed?".to_string(), "agent: Two files.".to_string()]), "whole words are rows, not old words");
    assert_eq!(none, (false, false, Vec::new()), "nothing was kept for the other session, so nothing is shown");
    assert!(again.is_none(), "and what was kept is gone once the Thread took it");
}
