//! A session that a pane was told of is noted as said (`sessions::said`), for the guess of an agent's own screen to leave out (`fix333_walk_faults_and_wider_walks`, item 2).
//!
//! Two roads tell a pane its session: the `Hello` of a Thread that is ready (every Thread says it, a side's and a fork's among them: each is a Terminal of its own that no
//! tab holds) and the hooks of an agent's own screen (`PaneStatus::session`). The guess of a screen's session (`Workspace::back_of`) is for the session that nobody said, so
//! what these two road say must reach it, and what is not a session must not.

use super::*;
use crate::sessions::{homes_for_test, said_ids, Homes};

#[gpui_kit::test]
fn the_session_a_thread_says_and_the_one_the_hooks_of_a_screen_name_are_noted_as_said(cx: &mut TestAppContext) {
    let _homes = homes_for_test(Homes { claude: "/nonexistent/claude".into(), codex: "/nonexistent/codex".into(), omp: "/nonexistent/omp".into(), pi: "/nonexistent/pi".into() });
    let (_session, thread) = pane(60, cx);
    // A Thread that starts, and then is ready in a session: the first hello says none.
    hear(cx, &thread, &up("Claude Code", "the-forks-id"));
    hear(cx, &thread, &[Event::Hello { who: "Claude Code".to_string(), cwd: "/work/app".to_string(), ready: false, session: Some("not-ready-yet".to_string()) }]);
    // The hooks of an agent's own screen name its session with the first word of the person, and the pane is told it by what the server says of it.
    let (_other, screen) = pane(61, cx);
    info(cx, &screen, "claude", Some("/work/app"), Some(says(AgentState::Done, 1, None)));
    let said = said_ids();
    assert_eq!(said, ["the-forks-id", "naming-test"], "what a Thread was in, and what the hooks named, in the order they were said; a hello that is not ready says no session");
}
