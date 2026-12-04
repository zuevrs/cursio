//! What the window keeps of an agent that asked to be signed in, through the real window (`sign_in_memory.rs`, his A1273): a Thread of Gemini shows the card, its tab is closed or a way is
//! chosen on it, and a plain new Thread takes the next agent that can be started, as does the page's lit agent. Nothing here starts an agent: the catalogue is the test's own (`sh` for
//! both names) and the Thread is told what a session would tell it.

use super::door_tests::{quiet_workspace, tab_of};
use super::limit_continue_window_tests::{own, settle, Scene, PANE};
use super::popover_kit::window;
use super::*;
use crate::chat::{AskKind, Event, Shape};
use crate::testkit::agent_sheet::test_home::TestHome;
use gpui_kit::TestAppContext;

const GEMINI: &str = "Gemini CLI";

/// A window of two tabs, the first a Thread of Gemini that has begun and not said anything, both agents of its catalogue here, and Gemini the agent used last anywhere.
fn gemini_thread(cx: &mut TestAppContext, name: &str) -> Scene {
    let home = TestHome::new(name);
    let project = home.project();
    let agents = vec![own(GEMINI, crate::testkit::PROGRAM_HERE), own("Claude Code", crate::testkit::PROGRAM_HERE)];
    let folder = project.clone();
    let (guard, handle, ws) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.builtin_agents = Some(false);
        ws.config.own_acp = agents;
        ws.projects.recents = projects::Recents::new(&[]);
        ws.projects.agents = Default::default();
        assert!(ws.projects.agents.note(Path::new("/projects/alpha"), "gemini-cli"), "Gemini is the agent used last");
        tab_of(&mut ws, &[PANE], "thread", window, cx);
        tab_of(&mut ws, &[PANE + 1], "other", window, cx);
        ws.active = 1;
        ws.panes[&PANE].terminal.update(cx, |terminal, _| terminal.cwd = Some(folder));
        ws
    });
    let hello = Event::Hello { who: GEMINI.into(), cwd: project.to_string_lossy().into_owned(), ready: false, session: None };
    tell(cx, handle, &ws, vec![Event::Reset, hello]);
    Scene { _guard: guard, handle, ws, _home: home }
}

/// The Thread of the first tab is told `events`, as the session it is of would tell it.
fn tell(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, ws: &Entity<Workspace>, events: Vec<Event>) {
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&PANE].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    });
    settle(cx, handle);
}

/// The card that says Gemini is not signed in, with a way to choose.
fn card() -> Event {
    Event::Ask {
        id: 1,
        what: AskKind::Question,
        title: "Gemini CLI is not signed in".into(),
        details: Vec::new(),
        offers: vec!["Log in with Google".into()],
        shape: Shape { sign_in: true, ..Shape::default() },
    }
}

/// The agent that a plain new Thread would take now, by its id.
fn takes(cx: &mut TestAppContext, scene: &Scene) -> Option<String> {
    cx.update(|cx| scene.ws.read(cx).agent_for_a_new_thread_in(None, cx)).map(|entry| entry.id)
}

/// The agent that the page of a new tab lights now.
fn lit_on_the_page(cx: &mut TestAppContext, scene: &Scene) -> String {
    cx.update(|cx| scene.ws.read(cx).start_list_for_new_tab(None).current)
}

#[gpui_kit::test]
fn a_tab_closed_at_the_card_does_not_give_the_agent_back_to_the_next_plain_thread(cx: &mut TestAppContext) {
    let scene = gemini_thread(cx, "sign-in-memory-closed");
    assert_eq!(takes(cx, &scene).as_deref(), Some("gemini-cli"), "nothing asked: the agent used last");
    assert_eq!(lit_on_the_page(cx, &scene), GEMINI, "and it is the one the page lights");
    // The card comes and the tab is closed with no new Thread opened in between.
    tell(cx, scene.handle, &scene.ws, vec![card()]);
    cx.update_window(scene.handle, |_, window, cx| scene.ws.update(cx, |ws, cx| ws.close_tab_at(0, window, cx))).expect("the window is open");
    settle(cx, scene.handle);
    assert_eq!(cx.update(|cx| scene.ws.read(cx).panes.len()), 1, "the Thread's pane is gone");
    assert_eq!(takes(cx, &scene).as_deref(), Some("claude-code"), "the window remembers that Gemini asked to sign in");
    assert_eq!(lit_on_the_page(cx, &scene), "Claude Code", "and the page lights the agent that the tab would take");
}

#[gpui_kit::test]
fn a_way_chosen_on_the_card_is_no_proof_and_the_agent_saying_something_after_it_is(cx: &mut TestAppContext) {
    let scene = gemini_thread(cx, "sign-in-memory-chosen");
    tell(cx, scene.handle, &scene.ws, vec![card()]);
    assert_eq!(takes(cx, &scene).as_deref(), Some("claude-code"), "the card is up in a pane that is open");
    // A way is chosen, and the sign-in goes on at the agent's own screen.
    tell(cx, scene.handle, &scene.ws, vec![Event::Answered { id: 1, label: Some("Log in with Google".into()), ok: true }, Event::Login { on: true }]);
    assert_eq!(takes(cx, &scene).as_deref(), Some("claude-code"), "a way was chosen: the agent has said nothing yet");
    // The screen is left, the Thread is up and the agent says something.
    tell(cx, scene.handle, &scene.ws, vec![Event::Login { on: false }]);
    assert_eq!(takes(cx, &scene).as_deref(), Some("claude-code"), "the sign-in is over and nothing was said");
    tell(cx, scene.handle, &scene.ws, vec![Event::Said { text: "Hello".into(), fresh: true }]);
    assert_eq!(takes(cx, &scene).as_deref(), Some("gemini-cli"), "the agent said something in a Thread: it is signed in, and the agent used last is taken again");
}
