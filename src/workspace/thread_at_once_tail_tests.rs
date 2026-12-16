//! A Thread that comes back from the agent's own screen to an OpenCode session (fix471, his A986b): what the agent's database says of the session is shown in the frame in which the
//! read ends, and where it says nothing the Thread shows the words that it said before the screen, as old words (with the line that says the agent is reading the screen).
//!
//! The windows are those of `thread_at_once_tests`; the database is made as `sessions::opencode_fixture` makes it, by the `sqlite3` that the reader uses, and a test that needs it says
//! so and passes where there is none.

use super::switch_timeline::clock_has;
use super::thread_at_once::{keep_words, take_words};
use super::thread_at_once_tests::{HERE, Scene, empty_window, folder, new_tab, with};
use super::*;
use crate::chat;
use crate::testkit::sessions::opencode_fixture::{Db, can_run};
use crate::switch_timeline::Stage;
use crate::testkit::scratch::Scratch;
use gpui_kit::TestAppContext;

/// The line that goes back to `session` of OpenCode with a stand-in program, never the agent's own adapter.
fn line(session: &str) -> String {
    format!("\"$CURSIO_BIN\" acp --name \"OpenCode\" --resume {session} -- /bin/sh\r")
}

fn left(user: bool, text: &str) -> chat::PreviewRow {
    chat::PreviewRow { user, text: text.into(), at: None }
}

/// What the Thread of `pane` shows of its preview: whether it stands, its rows as text, whether they are old words, whether the window still waits for the rows, and
/// whether the agent is still on its way up (which the line of a start needs, `live_line::Standing`).
fn shown(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> (bool, Vec<String>, bool, bool, bool) {
    with(cx, scene.1, &scene.2, move |ws, _, cx| {
        let terminal = ws.panes[&pane].terminal.read(cx);
        let log = terminal.chat().expect("the Thread is there");
        let rows = log.items.iter().map(|item| match item {
            chat::Item::User { text, .. } => format!("user: {text}"),
            chat::Item::Said(text) => format!("agent: {text}"),
            _ => "other".to_string(),
        });
        (log.previewing(), rows.collect(), log.preview_is_old(), terminal.preview_pending(), crate::chat_states::takes_words_while_starting(log))
    })
}

/// A home with the database of an OpenCode that has `session` with two exchanges in it, as a program that has closed it leaves it.
fn home_with_session(name: &str, session: &str) -> Option<Scratch> {
    let home = Scratch::new(name);
    let data = home.create().join(".local/share/opencode");
    std::fs::create_dir_all(&data).ok()?;
    let mut db = Db::new();
    db.exchange(session, 1, 7_000).exchange(session, 2, 8_000);
    db.make(&data.join("opencode.db"), true).then_some(home)
}

#[gpui_kit::test]
fn a_thread_that_goes_back_to_an_opencode_session_shows_the_rows_of_its_database_when_the_read_ends_and_none_of_the_words_it_left(cx: &mut TestAppContext) {
    if !can_run("a_thread_that_goes_back_to_an_opencode_session_shows_the_rows_of_its_database") {
        return;
    }
    // The hold on the rows (`PREVIEW_HOLD`) is measured on the clock that is stepped here, so a slow machine does not end it between two looks.
    let _clock = crate::widgets::step_clock_in_test();
    let home = home_with_session("tail-window-home", "oc-win-1").expect("the database is made");
    let _pin = crate::testkit::procinfo::pin_home_in_test(home.path().to_path_buf());
    // What the Thread said before the screen is not what the screen did, and is not shown where the record has rows.
    keep_words(HERE, "oc-win-1", PaneId::MAX, vec![left(true, "stale question"), left(false, "stale answer")]);
    let root = folder("tail-window-rows");
    let scene = empty_window(cx);
    let pane = new_tab(cx, &scene, &root, &line("oc-win-1"));
    let first = shown(cx, &scene, pane);
    cx.run_until_parked();
    let read = shown(cx, &scene, pane);
    let marked = clock_has(pane, Stage::TailShown);
    let leftover = take_words(HERE, "oc-win-1", PaneId::MAX);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!((first.0, first.3), (false, true), "at the first frame the rows are being read and the old words are not shown in their place: {first:?}");
    assert_eq!(read.1, ["user: question 1", "agent: answer 1", "user: question 2", "agent: answer 2"], "the rows of the database, and not the words that were left: {read:?}");
    assert_eq!((read.0, read.2, read.3), (true, false, false), "they are a preview of the record, not old words, and nothing waits for them any more");
    assert!(marked, "the clock of the start has the moment at which the rows of the record were shown");
    assert!(leftover.is_none(), "the words that were left were taken, so that none is left for a Thread that is not this one");
}

#[gpui_kit::test]
fn a_session_that_the_database_does_not_hold_shows_the_words_that_the_thread_left_as_old_words_when_the_read_ends_and_marks_nothing(cx: &mut TestAppContext) {
    if !can_run("a_session_that_the_database_does_not_hold") {
        return;
    }
    // A database that is here and holds another session only: the record is read, says nothing of this session, and the Thread falls back to its own words. The same is done for one of a
    // shape that was not seen.
    let _clock = crate::widgets::step_clock_in_test();
    let home = home_with_session("tail-window-other", "oc-other").expect("the database is made");
    let _pin = crate::testkit::procinfo::pin_home_in_test(home.path().to_path_buf());
    keep_words(HERE, "oc-win-2", PaneId::MAX, vec![left(true, "What changed?"), left(false, "Two files.")]);
    let root = folder("tail-window-old");
    let scene = empty_window(cx);
    let pane = new_tab(cx, &scene, &root, &line("oc-win-2"));
    let first = shown(cx, &scene, pane);
    cx.run_until_parked();
    let read = shown(cx, &scene, pane);
    let marked = clock_has(pane, Stage::TailShown);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!((first.0, first.3), (false, true), "while the record is read the old words are not shown in its place: {first:?}");
    assert_eq!(read.1, ["user: What changed?", "agent: Two files."], "the words that it said before its pane went to the screen: {read:?}");
    assert_eq!((read.0, read.2, read.3), (true, true, false), "they stand as the preview, are old words, and nothing waits for them");
    assert!(read.4, "the agent is still on its way up, which is what the line over old words says (`start_line_old_words` pins the words)");
    assert!(!marked, "no row of the record was shown, so the clock has no such moment");
}

#[gpui_kit::test]
fn where_the_agent_has_made_no_database_the_words_that_the_thread_left_are_shown_at_the_first_frame(cx: &mut TestAppContext) {
    // No database, so nothing to wait for: the card reads nothing and the Thread is as it was before the card read a database at all (the stand-in agents of the scripted runs are here).
    let home = Scratch::new("tail-window-nodb");
    let _pin = crate::testkit::procinfo::pin_home_in_test(home.create().to_path_buf());
    keep_words(HERE, "oc-win-4", PaneId::MAX, vec![left(true, "What changed?"), left(false, "Two files.")]);
    let root = folder("tail-window-nodb-root");
    let scene = empty_window(cx);
    let pane = new_tab(cx, &scene, &root, &line("oc-win-4"));
    let first = shown(cx, &scene, pane);
    let marked = clock_has(pane, Stage::TailShown);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(first.1, ["user: What changed?", "agent: Two files."], "at its first frame, with no read to wait for: {first:?}");
    assert_eq!((first.0, first.2, first.3), (true, true, false), "they stand as the preview, are old words, and nothing waits for them");
    assert!(!marked);
}

#[gpui_kit::test]
fn a_thread_with_no_words_left_and_no_rows_in_the_record_shows_nothing_and_ends_its_wait(cx: &mut TestAppContext) {
    let home = Scratch::new("tail-window-nothing");
    let _pin = crate::testkit::procinfo::pin_home_in_test(home.create().to_path_buf());
    let root = folder("tail-window-none");
    let scene = empty_window(cx);
    let pane = new_tab(cx, &scene, &root, &line("oc-win-3"));
    cx.run_until_parked();
    let read = shown(cx, &scene, pane);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!((read.0, read.1.len(), read.2, read.3), (false, 0, false, false), "no rows, no old words and no wait: the Thread is as it was before the record was read at all: {read:?}");
}
