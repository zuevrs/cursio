//! A session that a pane holds is not started a second time by a row, a link or the search, in whichever window of the app the person is: a window of an agent finds the panes of the window it
//! came from (`home_holder_of_session`), and the panes of the other windows of agents of that window too. A second program on one session ends in an error Thread, where the person was told
//! where the session is.

use super::agent_window_move_tests::{five_tabs, move_it, seat_of};
use super::*;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_session_held_in_another_window_of_an_agent_is_found_from_the_window_of_an_agent(cx: &mut TestAppContext) {
    let (_guard, handle, first) = five_tabs(cx);
    assert!(move_it(cx, handle, &first, 2), "the first agent is out");
    assert!(move_it(cx, handle, &first, 4), "and the second is out in a window of its own");
    let ((_, two), (_, four)) = (seat_of(cx, &first, 2), seat_of(cx, &first, 4));
    let ask = |cx: &mut TestAppContext, workspace: &Entity<Workspace>, session: &str| {
        let session = session.to_string();
        let workspace = workspace.clone();
        cx.update(|cx| workspace.read(cx).holder_of_session(PaneId::MAX, &session, cx)).map(|holder| holder.pane)
    };
    assert_eq!(ask(cx, &two, "session-four"), Some(4), "the window of the first agent finds the second, and goes to it");
    assert_eq!(ask(cx, &four, "session-two"), Some(2), "and the window of the second finds the first");
    assert_eq!(ask(cx, &two, "session-two"), Some(2), "a window finds what it holds itself");
    assert_eq!(ask(cx, &two, "another-session"), None, "and a session that no pane holds is held by none");
    assert_eq!(ask(cx, &first, "session-four"), Some(4), "the first window finds both, as before");
}
