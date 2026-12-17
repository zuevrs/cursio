//! Hermes Agent on a Computer whose server is new. The other tests of this folder name Claude Code, Codex and omp; Hermes's hooks run apart from its pane, in one gateway that all its screens share, so what
//! brings it back is only the record that the window kept (its session, and whether it was a Thread) and the line of its own card. The Thread goes back to the session it was in, in the pane it was in, and a
//! Hermes that never said its session is not begun again as a new one. No agent runs: the Computer is a far end in this process.

use super::*;

/// A session as Hermes names one: `local-` and 64 hexadecimal characters.
const SESSION: &str = "local-226a7baa48acefb6d8e9dcae6fadecd201098dd85883c3da21a7130c7613dc02";

#[gpui_kit::test]
fn a_thread_of_hermes_on_a_computer_whose_server_is_new_goes_back_to_the_session_it_was_in(cx: &mut TestAppContext) {
    let state = layout(&[(10, Some(saved(Product::Hermes, "Hermes Agent", Some(SESSION), true))), (11, None)]);
    let (_guard, handle, ws) = restored(cx, state, Given::default());
    told(cx, handle, &ws, Some(&["hermes"]));
    let line = thread_line(Product::Hermes, SESSION);
    assert!(line.contains(&format!("--resume {SESSION}")), "the line of the card names the session that Hermes was in: {line}");
    assert_eq!(started_with(cx, &ws), [Some(line), None], "the Thread goes back to its session in the pane it was in, and the shell beside it is left as it is");
}

#[gpui_kit::test]
fn a_hermes_that_never_said_its_session_is_not_begun_again_as_a_new_one(cx: &mut TestAppContext) {
    let state = layout(&[(10, Some(saved(Product::Hermes, "Hermes Agent", None, true)))]);
    let (_guard, handle, ws) = restored(cx, state, Given::default());
    told(cx, handle, &ws, Some(&["hermes"]));
    assert_eq!(started_with(cx, &ws), [None], "a new session of an agent is never begun for a person who did not ask for one");
    for screen in screens(cx, &ws) {
        assert!(screen.contains("No session ID was reported."), "the pane says that the agent was here and no session was reported: {screen:?}");
    }
    assert_eq!(waiting(cx, &ws), 0);
}
