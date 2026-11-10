//! A Thread that went on with another agent and was not spoken to since, shown on the agent's own screen and back, keeps what it was above the agent's
//! session (found by a long chain of steps, cut down to four: send, switch the agent, Show Terminal, Show Thread).
//!
//! The rows of the agent before, the note of the switch and the card of the pointer are the window's own: the agent's files hold none of them, and the pointer
//! waits for the person's first words. The Thread files them under its session, and a trip to the screen finds them there where the agent went back to that
//! session. Where the agent has written none (nothing was said to it) its screen begins anew, and the Thread that comes of that screen began another session
//! than the one the rows were filed with: it came back empty, and the person's messages above the switch were gone.

use super::super::across_window_tests::{after_a_turn, comes_up, go_on_with, shape};
use super::super::limit_continue_window_tests::no_accounts;
use super::switch_unwritten_tests::{folder, homes_in, let_card_in, screen_is_up, with};
use super::*;
use crate::chat::How;
use crate::sessions;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_thread_that_went_on_and_was_not_spoken_to_keeps_its_rows_over_a_trip_to_the_screen_and_back(cx: &mut TestAppContext) {
    let _store = no_accounts("trip-rows");
    let dir = folder("trip-rows-homes");
    let _homes = sessions::homes_for_test(homes_in(&dir));
    let scene = after_a_turn(cx, "trip-rows", How::Fine, "Arithmetic");
    let codex = go_on_with(cx, &scene, "codex");
    comes_up(cx, &scene, codex, "Codex", "trip-rows-codex");
    let above = shape(cx, &scene, codex);
    assert_eq!(above.len(), 5, "the person's message, the answer, its end, the note of the switch and the card of the pointer: {above:?}");
    let root = scene._home.project();

    // Show Terminal: Codex wrote nothing of this Thread, so its screen begins anew.
    let screen = with(cx, scene.handle, &scene.ws, |ws, window, cx| {
        ws.switch_form_with(codex, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(screen, codex, "the screen takes the place of the Thread");
    with(cx, scene.handle, &scene.ws, |ws, _, cx| {
        screen_is_up(ws, screen, "codex", &root, cx);
        let_card_in(ws, screen, Duration::from_millis(400));
        ws.watch_switch(screen, cx);
        ws.panes.get_mut(&screen).expect("the pane").switching = None;
    });

    // Show Thread: a Thread of Codex that begins anew, with the rows that the first one had.
    let thread = with(cx, scene.handle, &scene.ws, |ws, window, cx| {
        ws.switch_form_with(screen, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(thread, screen, "the Thread takes the place of the screen");
    comes_up(cx, &scene, thread, "Codex", "trip-rows-codex-again");
    assert_eq!(shape(cx, &scene, thread), above, "the rows above the Thread, and the card of its pointer, are there after the trip");
    let _ = std::fs::remove_dir_all(&dir);
}
