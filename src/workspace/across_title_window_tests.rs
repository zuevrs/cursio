//! Where the title that a Thread carried and the title that an agent keeps for its session meet (`fix179_switch_followups`, t2, b700). A Thread that goes on
//! with another agent has ONE title, the one it had (`Across`, `fix176` t1); an agent's own title for its session is written down under the agent and the
//! session and put back when that session is told again with none said (`thread_titles`, `fix175` t5). The new agent names its session after the pointer
//! alone (`Continue Claude Code handoff`), the window rightly does not take that for the Thread's title, but the second rule wrote it down all the same, and
//! a trip to the agent's screen and back, or a window that was opened again, put it back over the title the Thread carried.
//!
//! Nothing here starts an agent: the catalogue is the test's own, and the Thread is told what a session would tell it.

use super::across_window_tests::{after_a_turn, comes_up, go_on_with, hear, names_the_session, title_of};
use super::limit_continue_window_tests::no_accounts;
use crate::chat::{Event, How};
use gpui_kit::TestAppContext;

/// What a new agent names its session after the pointer to a brief, as the real Codex did.
const NAMED_AFTER_THE_POINTER: &str = "Continue Claude Code handoff";

#[gpui_kit::test]
fn the_name_that_the_new_agent_gave_its_session_is_not_put_back_over_the_title_the_thread_carried(cx: &mut TestAppContext) {
    let _titles = crate::thread_usage::use_test_dir("across-title-kept");
    let _store = no_accounts("across-title-kept");
    let scene = after_a_turn(cx, "across-title-kept", How::Fine, "Arithmetic");
    let codex = go_on_with(cx, &scene, "codex");
    comes_up(cx, &scene, codex, "Codex", "across-title-kept-codex");
    // Codex names the session after the pointer: it says so as an event of the conversation and as the title of its screen.
    hear(cx, &scene, codex, &[Event::Titled { title: Some(NAMED_AFTER_THE_POINTER.to_string()) }]);
    names_the_session(cx, &scene, codex, NAMED_AFTER_THE_POINTER);
    assert_eq!(title_of(cx, &scene, codex).as_deref(), Some("Arithmetic"), "the Thread keeps the title it had while the agent names the session");

    // The same session is told again from its beginning with no title said (a Thread that went to the agent's screen and came back, a window that was opened
    // again): the head says the title that was carried, and not the agent's name for the session.
    hear(cx, &scene, codex, &[Event::Reset]);
    comes_up(cx, &scene, codex, "Codex", "across-title-kept-codex");
    assert_eq!(title_of(cx, &scene, codex).as_deref(), Some("Arithmetic"), "the head says the carried title");
    let heading = cx.update(|cx| scene.ws.read(cx).panes[&codex].terminal.read(cx).heading());
    assert_eq!(heading, "Arithmetic", "and so does what the tab and the rail are called by");
    let told = cx.update(|cx| scene.ws.read(cx).panes[&codex].terminal.read(cx).chat().and_then(|log| log.title.clone()));
    assert_ne!(told.as_deref(), Some(NAMED_AFTER_THE_POINTER), "and the conversation was not given the pointer's name as its own");
}

#[gpui_kit::test]
fn a_thread_that_never_went_on_still_has_the_title_its_agent_gave_the_session_put_back(cx: &mut TestAppContext) {
    // The rule of `fix175` stands where nothing was carried: a Thread of one agent that the agent named, told again with no title, is called by that name.
    let _titles = crate::thread_usage::use_test_dir("across-title-free");
    let _store = no_accounts("across-title-free");
    let scene = after_a_turn(cx, "across-title-free", How::Fine, "Arithmetic");
    let pane = super::across_window_tests::PANE;
    hear(cx, &scene, pane, &[Event::Titled { title: Some("Sums and products".to_string()) }]);
    hear(cx, &scene, pane, &[Event::Reset]);
    comes_up(cx, &scene, pane, "Claude Code", "across-title-free-claude");
    let told = cx.update(|cx| scene.ws.read(cx).panes[&pane].terminal.read(cx).chat().and_then(|log| log.title.clone()));
    assert_eq!(told.as_deref(), Some("Sums and products"), "a title that an agent said for its session is put back where nothing was carried");
}
