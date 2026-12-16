//! The words that a Thread leaves for its way back from the agent's own screen (`keep_words`) are that Thread's own: found by the computer, the session and the pane that it has been in
//! since it left (`hand_on`). Two Threads in one session (the window has a holder for that case: a pane that was opened again, two windows, a stand-in that hands out one id twice) each get
//! their own tail back, whichever of them comes back first; one id on two computers is two sessions; and what an earlier trip left (its screen was closed, so nobody took it) is not called the
//! whole of a session by a screen that nothing was sent on. A Thread that left nothing of its own still takes what its session was left with on its computer: that is shared history.
//!
//! The list is tried by itself first, then through the real switches of a window that is a stand-in (nothing is started: what a Thread said is said by the test, and the screen is the one
//! that the test says is up), as `thread_at_once_whole_tests` does for one Thread.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::switch_unwritten_tests::{Scene, folder, let_card_in, screen_is_up, session_of, stand_in};
use super::thread_at_once::{hand_on, keep_words, take_kept, take_words, words_are_whole};
use super::thread_at_once_tests::{HERE, with};
use super::*;
use crate::chat;
use crate::sessions::Product;
use gpui_kit::TestAppContext;
use std::collections::HashSet;
use std::time::Duration;

const FIRST: PaneId = 81;
const SECOND: PaneId = 82;

fn rows(text: &str) -> Vec<chat::PreviewRow> {
    vec![chat::PreviewRow { user: true, text: text.into(), at: None }]
}

/// The first word of what a take gave, or none.
fn first_word(taken: Option<Vec<chat::PreviewRow>>) -> Option<String> {
    taken.and_then(|rows| rows.first().map(|row| row.text.clone()))
}

#[test]
fn one_session_id_on_two_computers_gives_each_its_own_words_and_never_the_other_computers() {
    // Each computer numbers its own panes, so the same pane number is on both too.
    keep_words(HERE, "s-1", 5, rows("tail on this Mac"));
    keep_words("devbox", "s-1", 5, rows("tail on devbox"));
    assert_eq!(first_word(take_words("devbox", "s-1", 5)).as_deref(), Some("tail on devbox"), "devbox comes back to what it left, though this Mac left words in the same session first");
    assert_eq!(first_word(take_words(HERE, "s-1", 5)).as_deref(), Some("tail on this Mac"), "and this Mac to what it left: the later keep of devbox did not let go of it");
    keep_words("devbox", "s-2", 6, rows("only devbox has this session"));
    assert!(take_words(HERE, "s-2", 7).is_none(), "a Thread on this Mac that left nothing is not given the words of another computer's session, though the id is the same");
    assert!(take_words("elsewhere", "s-2", 8).is_none(), "nor a third computer");
    assert_eq!(first_word(take_words("devbox", "s-2", 9)).as_deref(), Some("only devbox has this session"), "a Thread on devbox that left nothing takes what its session was left with there");
}

#[test]
fn two_threads_of_one_session_get_their_own_words_whichever_comes_back_first() {
    for order in [[1, 2], [2, 1]] {
        keep_words(HERE, "s-1", 1, rows("tail of the first"));
        keep_words(HERE, "s-1", 2, rows("tail of the second"));
        for pane in order {
            let want = if pane == 1 { "tail of the first" } else { "tail of the second" };
            assert_eq!(first_word(take_words(HERE, "s-1", pane)).as_deref(), Some(want), "order {order:?}: pane {pane} comes back to its own words");
        }
        assert!(take_words(HERE, "s-1", 3).is_none(), "order {order:?}: nothing is left once both came back");
    }
}

#[test]
fn a_thread_that_left_nothing_of_its_own_takes_the_latest_of_its_session_once_and_then_the_one_before() {
    keep_words(HERE, "s-1", 1, rows("older"));
    keep_words(HERE, "s-1", 2, rows("latest"));
    keep_words(HERE, "s-9", 3, rows("another session"));
    assert_eq!(first_word(take_words(HERE, "s-1", 20)).as_deref(), Some("latest"), "a Thread that was opened from the list of sessions takes the latest");
    assert_eq!(first_word(take_words(HERE, "s-1", 21)).as_deref(), Some("older"), "the next one takes the one before: each was taken once");
    assert!(take_words(HERE, "s-1", 22).is_none(), "and then there is none");
    assert_eq!(first_word(take_words(HERE, "s-9", 3)).as_deref(), Some("another session"), "the words of another session were never touched");
}

#[test]
fn what_a_thread_left_goes_on_with_its_pane_through_both_switches_and_to_no_other_pane() {
    keep_words(HERE, "s-1", 1, rows("tail"));
    keep_words(HERE, "s-1", 7, rows("tail of the other Thread"));
    keep_words("devbox", "s-1", 2, rows("tail on devbox, in a pane with the number that the screen will have"));
    // `Show Terminal` (pane 1 is let go of for pane 2) and `Show Thread` (pane 2 for pane 3).
    hand_on(HERE, 1, 2);
    hand_on(HERE, 2, 3);
    assert_eq!(first_word(take_words(HERE, "s-1", 3)).as_deref(), Some("tail"), "the Thread that comes back finds what the first one left");
    assert_eq!(first_word(take_words(HERE, "s-1", 7)).as_deref(), Some("tail of the other Thread"), "the other Thread's words stayed under its own number");
    assert_eq!(
        first_word(take_words("devbox", "s-1", 2)).as_deref(),
        Some("tail on devbox, in a pane with the number that the screen will have"),
        "a pane of another computer with the same number is none of this"
    );
}

#[test]
fn a_thread_that_leaves_again_lets_go_of_its_own_earlier_words_and_of_no_others() {
    keep_words(HERE, "s-1", 1, rows("first trip"));
    keep_words(HERE, "s-1", 2, rows("the other Thread"));
    keep_words(HERE, "s-1", 1, rows("second trip"));
    assert_eq!(first_word(take_words(HERE, "s-1", 1)).as_deref(), Some("second trip"), "the latest trip of the Thread");
    assert_eq!(first_word(take_words(HERE, "s-1", 20)).as_deref(), Some("the other Thread"), "the other Thread's words were not let go of");
    assert!(take_words(HERE, "s-1", 21).is_none(), "and the first trip was: nothing older is left for a Thread that left nothing");
    keep_words(HERE, "s-1", 4, rows("kept once"));
    keep_words(HERE, "s-2", 4, Vec::new());
    assert!(take_words(HERE, "s-1", 4).is_none(), "a Thread that left nothing, in whatever session, lets go of what it kept before");
}

#[test]
fn words_are_called_the_whole_of_a_session_only_by_the_screen_of_the_thread_that_left_them() {
    keep_words(HERE, "s-1", 1, rows("from an earlier trip, whose screen was closed"));
    // Another screen of the session comes back to a Thread and nothing was sent on it.
    words_are_whole(HERE, "s-1", 2);
    assert_eq!(take_kept(HERE, "s-1", 9).map(|(_, whole)| whole), Some(false), "what the Thread that is not that screen's took is old words, as it was left");
    keep_words(HERE, "s-1", 3, rows("own"));
    words_are_whole(HERE, "s-1", 3);
    assert_eq!(take_kept(HERE, "s-1", 3).map(|(_, whole)| whole), Some(true), "a screen that nothing was sent on gives its own Thread's words back as the whole");
    keep_words(HERE, "s-1", 4, rows("a pane of this Mac has the number"));
    words_are_whole("devbox", "s-1", 4);
    assert_eq!(take_kept(HERE, "s-1", 4).map(|(_, whole)| whole), Some(false), "a screen of another computer says nothing of these");
}

/// A trip of one Thread as it always was: nothing else is in the window and the words come back as the whole of the session.
#[test]
fn the_trip_of_a_lone_thread_is_as_it_was() {
    keep_words(HERE, "lone", 10, rows("said"));
    hand_on(HERE, 10, 11);
    words_are_whole(HERE, "lone", 11);
    hand_on(HERE, 11, 12);
    assert_eq!(take_kept(HERE, "lone", 12).map(|(words, whole)| (first_word(Some(words)), whole)), Some((Some("said".to_string()), true)));
    assert!(take_kept(HERE, "lone", 12).is_none(), "and they are taken once");
}

/// What the Thread of a pane shows of its preview at its first frame: whether it stands, whether the words are old, and its rows as text.
type Shown = (bool, bool, Vec<String>);

fn shown(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Shown {
    with(cx, scene.1, &scene.2, move |ws, _, cx| {
        let log = ws.panes[&pane].terminal.read(cx).chat().expect("the Thread is there");
        let rows = log.items.iter().filter_map(|item| match item {
            chat::Item::User { text, .. } => Some(format!("user: {text}")),
            chat::Item::Said(text) => Some(format!("agent: {text}")),
            _ => None,
        });
        (log.previewing(), log.preview_is_old(), rows.collect())
    })
}

/// A window with one tab of the panes `panes`, each the Thread of Cursor Agent in `session`, and what each said in it: a question and an answer that name the pane.
fn threads_in_one_session(cx: &mut TestAppContext, panes: &[PaneId], session: &str, root: &Path) -> Scene {
    let (panes, session, root) = (panes.to_vec(), session.to_string(), root.to_path_buf());
    window(cx, move |window, cx| {
        let product = Product::Cursor;
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: product.name().to_string(), command: stand_in(product) });
        tab_of(&mut ws, &panes, "work", window, cx);
        ws.active = 0;
        for pane in &panes {
            ws.panes[pane].terminal.update(cx, |terminal, cx| {
                terminal.started_as(&stand_in(product));
                terminal.cwd = Some(root.clone());
                let told = [
                    chat::Event::Reset,
                    chat::Event::Hello { who: product.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(session.clone()) },
                    chat::Event::User { text: format!("question of pane {pane}"), queued: false, files: Vec::new() },
                    chat::Event::Said { text: format!("answer of pane {pane}"), fresh: true },
                ];
                terminal.hears(&told, cx);
            });
        }
        ws
    })
}

/// `Show Terminal` on `pane`: the screen that takes its place, up and settled as the test says it is (nothing was sent on it).
fn to_the_screen(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, root: &Path) -> PaneId {
    let root = root.to_path_buf();
    with(cx, scene.1, &scene.2, move |ws, window, cx| {
        let before: HashSet<PaneId> = ws.panes.keys().copied().collect();
        ws.switch_form_with(pane, None, false, window, cx);
        let screen = ws.panes.keys().copied().find(|id| !before.contains(id)).expect("the screen takes the place of the Thread");
        screen_is_up(ws, screen, Product::Cursor.key(), &root, cx);
        let_card_in(ws, screen, Duration::from_millis(400));
        ws.watch_switch(screen, cx);
        ws.panes.get_mut(&screen).expect("the pane").switching = None;
        screen
    })
}

/// `Show Thread` on the screen `screen`: the Thread that takes its place.
fn back_to_the_thread(cx: &mut TestAppContext, scene: &Scene, screen: PaneId) -> PaneId {
    with(cx, scene.1, &scene.2, move |ws, window, cx| {
        let before: HashSet<PaneId> = ws.panes.keys().copied().collect();
        ws.switch_form_with(screen, None, false, window, cx);
        ws.panes.keys().copied().find(|id| !before.contains(id)).expect("the Thread takes the place of the screen")
    })
}

/// The rows of what the Thread that was `pane` said, as `threads_in_one_session` made them.
fn own_rows(pane: PaneId) -> Vec<String> {
    vec![format!("user: question of pane {pane}"), format!("agent: answer of pane {pane}")]
}

/// Two Threads in one session go to the agent's own screen, one and then the other, and come back in the order `order`: what each shows at its first frame.
fn two_threads_trip(cx: &mut TestAppContext, name: &str, order: [PaneId; 2]) -> [(PaneId, Shown); 2] {
    let dir = folder(name);
    let (root, session) = (dir.join("project"), session_of(Product::Cursor));
    let scene = threads_in_one_session(cx, &[FIRST, SECOND], &session, &root);
    let screens = [FIRST, SECOND].map(|pane| (pane, to_the_screen(cx, &scene, pane, &root)));
    let screen_of = |pane: PaneId| screens.iter().find(|(of, _)| *of == pane).map(|(_, screen)| *screen).expect("the pane went to a screen");
    let threads = order.map(|pane| (pane, back_to_the_thread(cx, &scene, screen_of(pane))));
    let trips = threads.map(|(pane, thread)| (pane, shown(cx, &scene, thread)));
    let _ = std::fs::remove_dir_all(&dir);
    trips
}

fn assert_each_has_its_own(trips: &[(PaneId, Shown); 2]) {
    for (pane, (previewing, old, rows)) in trips {
        assert_eq!(rows, &own_rows(*pane), "the Thread that was pane {pane} comes back to what it said, and not to the other Thread's words");
        assert!(*previewing && !*old, "nothing was sent on its screen, so they stand as the rows of its session and are no old words");
    }
}

#[gpui_kit::test]
fn two_threads_in_one_session_each_come_back_from_the_screen_to_their_own_words_the_first_first(cx: &mut TestAppContext) {
    assert_each_has_its_own(&two_threads_trip(cx, "panes-first-first", [FIRST, SECOND]));
}

#[gpui_kit::test]
fn two_threads_in_one_session_each_come_back_from_the_screen_to_their_own_words_the_second_first(cx: &mut TestAppContext) {
    assert_each_has_its_own(&two_threads_trip(cx, "panes-second-first", [SECOND, FIRST]));
}

#[gpui_kit::test]
fn a_thread_on_another_computer_is_given_its_own_words_and_leaves_the_words_of_this_mac_alone(cx: &mut TestAppContext) {
    // This Mac has words in a session of the same id, left by a Thread that no pane of this window is.
    let dir = folder("panes-computers");
    let (root, session) = (dir.join("project"), session_of(Product::Cursor));
    keep_words(HERE, &session, PaneId::MAX, rows("words of the Thread on this Mac"));
    let scene = threads_in_one_session(cx, &[FIRST], &session, &root);
    with(cx, scene.1, &scene.2, |ws, _, _| ws.machine = Some("devbox".to_string()));
    let screen = to_the_screen(cx, &scene, FIRST, &root);
    let back = back_to_the_thread(cx, &scene, screen);
    let on_devbox = shown(cx, &scene, back);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(on_devbox.2, own_rows(FIRST), "the Thread on devbox comes back to what it said there, and not to the words that this Mac left in the session of the same id");
    assert_eq!(first_word(take_words(HERE, &session, PaneId::MAX)).as_deref(), Some("words of the Thread on this Mac"), "which are still there for the Thread that left them");
}

#[gpui_kit::test]
fn words_that_an_earlier_trip_left_are_old_words_for_a_screen_that_nothing_was_sent_on_and_not_the_whole_of_its_session(cx: &mut TestAppContext) {
    let dir = folder("panes-stale");
    let (root, session) = (dir.join("project"), session_of(Product::Cursor));
    let scene = threads_in_one_session(cx, &[FIRST], &session, &root);
    let screen = to_the_screen(cx, &scene, FIRST, &root);
    // The screen is one that has no words of its own (what its Thread left is gone), and the list holds words that a Thread of the session left on an earlier trip, whose
    // screen was closed: history of the session, and older than it.
    let _ = take_words(HERE, &session, screen);
    keep_words(HERE, &session, PaneId::MAX, rows("said before the typing on a screen that was closed"));
    let back = back_to_the_thread(cx, &scene, screen);
    let (previewing, old, rows_shown) = shown(cx, &scene, back);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(rows_shown, ["user: said before the typing on a screen that was closed"], "the Thread that comes back has what its session was left with");
    assert!(previewing && old, "and they are old words, for the agent's replay to take the place of: that nothing was sent on this screen says nothing of whether they are all that was said");
}
