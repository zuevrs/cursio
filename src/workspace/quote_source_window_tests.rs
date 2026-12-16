//! The chip of a quote that was sent, pressed (`ChatEvent::QuoteSource`, `Workspace::open_quote_source`): the window goes to the Thread that the passage was said in and shows the passage there,
//! with Back to the pane that was pressed; where the session is not on this computer, or is the agent's own screen, or the agent is not known, nothing is opened in its place and the pane says so.
//! The panes are stand-ins that have told their sessions (`begins_a_thread`): no agent is started and no file of an agent is read.

use super::agent_door_tests::{begins_a_thread, window_of};
use super::float_window_tests::run;
use super::*;
use crate::chat::{Event as Said, Item};
use crate::chat_ui::quoted_passages as passages;
use crate::handoff::{Spoken, Told};
use crate::testkit::agent_sheet::test_home::TestHome;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// What the Thread of pane 1 says: the person's words, then the agent's.
const SAID: [(bool, &str); 3] = [(true, "Why does login fail?\n\nIt worked on Monday."), (false, "The token is old."), (false, "I renewed it.")];

fn anchor_of(told: &[(bool, &str)], text: &str) -> Box<crate::chat_ui::PassageAnchor> {
    let source = passages::source_of(&Told { spoken: told.iter().map(|(by_person, text)| Spoken { by_person: *by_person, text: text.to_string() }).collect(), cut: false });
    Box::new(source.passages.iter().find(|passage| passage.text == text).expect("the passage is listed").anchor.clone())
}

/// The pane `id` has said `told`, in the Thread that it began.
fn tells(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId, told: &[(bool, &str)]) {
    let events: Vec<Said> = told
        .iter()
        .map(|(by_person, text)| {
            if *by_person { Said::User { text: text.to_string(), queued: false, files: Vec::new() } } else { Said::Said { text: text.to_string(), fresh: true } }
        })
        .collect();
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&id].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    });
    cx.run_until_parked();
}

/// Two Threads in one tab, the first of which has said `SAID`, with the keyboard in the second.
fn two_threads(cx: &mut TestAppContext, home: &TestHome) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = window_of(cx, home, &[(1, "claude"), (2, "claude")], false);
    begins_a_thread(&workspace, 1, "Claude Code", home, cx);
    begins_a_thread(&workspace, 2, "Claude Code", home, cx);
    tells(cx, &workspace, 1, &SAID);
    run(cx, handle, &workspace, |ws, window, cx| ws.focus_pane(2, window, cx));
    (guard, handle, workspace)
}

fn focused(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// The item of pane `id` that is lit, with the words of it.
fn lit_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Option<String> {
    cx.update(|cx| {
        let pane = &workspace.read(cx).panes[&id];
        let at = pane.chat.as_ref()?.read(cx).lit_item()?;
        match pane.terminal.read(cx).chat()?.items.get(at)? {
            Item::User { text, .. } | Item::Said(text) => Some(text.clone()),
            _ => None,
        }
    })
}

fn said_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Vec<String> {
    cx.update(|cx| {
        let log = workspace.read(cx).panes[&id].terminal.read(cx).chat().map(|log| log.items.clone()).unwrap_or_default();
        log.into_iter()
            .filter_map(|item| match item {
                Item::Note { text, bad: true } => Some(text),
                _ => None,
            })
            .collect()
    })
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, session: &str, anchor: Box<crate::chat_ui::PassageAnchor>) {
    let session = session.to_string();
    run(cx, handle, workspace, move |ws, window, cx| ws.open_quote_source(2, "claude", &session, "Fix the login bug", anchor, window, cx));
}

#[gpui_kit::test]
fn a_quote_takes_the_window_to_the_pane_that_holds_the_thread_lights_the_passage_and_back_returns(cx: &mut TestAppContext) {
    let home = TestHome::new("quote-jump");
    let (_guard, handle, workspace) = two_threads(cx, &home);
    assert_eq!(focused(cx, &workspace), 2);
    press(cx, handle, &workspace, "agent-door-1", anchor_of(&SAID, "It worked on Monday."));
    assert_eq!(focused(cx, &workspace), 1, "the keyboard is in the Thread that said it");
    let lit = lit_in(cx, &workspace, 1).expect("a passage is lit");
    assert!(lit.contains("It worked on Monday."), "the message that has the passage: {lit:?}");
    assert!(said_in(cx, &workspace, 1).is_empty() && said_in(cx, &workspace, 2).is_empty(), "nothing is said of a passage that is found");
    assert!(cx.update(|cx| workspace.read(cx).nav_can(false)), "there is a way back");
    run(cx, handle, &workspace, |ws, window, cx| ws.nav_go(false, window, cx));
    assert_eq!(focused(cx, &workspace), 2, "Back is the pane where the quote was pressed");
}

#[gpui_kit::test]
fn a_quote_of_the_thread_it_is_pressed_in_lights_the_passage_there_and_moves_nothing(cx: &mut TestAppContext) {
    let home = TestHome::new("quote-same");
    let (_guard, handle, workspace) = two_threads(cx, &home);
    run(cx, handle, &workspace, |ws, window, cx| ws.focus_pane(1, window, cx));
    run(cx, handle, &workspace, |ws, window, cx| {
        ws.open_quote_source(1, "claude", "agent-door-1", "Fix the login bug", anchor_of(&SAID, "The token is old."), window, cx)
    });
    assert_eq!(focused(cx, &workspace), 1);
    assert_eq!(lit_in(cx, &workspace, 1).as_deref(), Some("The token is old."));
}

#[gpui_kit::test]
fn a_passage_that_the_thread_does_not_say_any_more_shows_nothing_and_the_thread_says_so(cx: &mut TestAppContext) {
    let home = TestHome::new("quote-gone");
    let (_guard, handle, workspace) = two_threads(cx, &home);
    let edited = [(true, "Why does login fail?"), (false, "It worked on Tuesday.")];
    press(cx, handle, &workspace, "agent-door-1", anchor_of(&edited, "It worked on Tuesday."));
    assert_eq!(focused(cx, &workspace), 1, "the Thread is still the one that said it, so it is shown");
    assert_eq!(lit_in(cx, &workspace, 1), None, "a passage that is not there is not guessed at");
    let said = said_in(cx, &workspace, 1);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("Fix the login bug"), "it names the Thread that was quoted: {said:?}");
}

#[gpui_kit::test]
fn a_session_that_is_not_on_this_computer_opens_nothing_and_the_pane_says_so(cx: &mut TestAppContext) {
    let home = TestHome::new("quote-away");
    let (_guard, handle, workspace) = two_threads(cx, &home);
    let tabs = cx.update(|cx| workspace.read(cx).tabs.len());
    press(cx, handle, &workspace, "a-session-this-computer-never-had", anchor_of(&SAID, "The token is old."));
    let (after, note) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.tabs.len(), ws.panes[&2].note.as_ref().map(|note| (note.bad, note.text.clone())))
    });
    assert_eq!(after, tabs, "no tab was opened");
    assert_eq!(focused(cx, &workspace), 2, "and the keyboard stays where it was");
    let (bad, text) = note.expect("the pane says so");
    assert!(bad && text.contains("Fix the login bug"), "{text:?}");
    assert!(!cx.update(|cx| workspace.read(cx).nav_can(false)), "there is no way back from a place that was not gone to");
}

#[gpui_kit::test]
fn an_agent_that_this_version_does_not_know_opens_nothing_and_the_pane_says_so(cx: &mut TestAppContext) {
    let home = TestHome::new("quote-unknown");
    let (_guard, handle, workspace) = two_threads(cx, &home);
    let anchor = anchor_of(&SAID, "The token is old.");
    run(cx, handle, &workspace, move |ws, window, cx| ws.open_quote_source(2, "an-agent-of-the-future", "agent-door-1", "Fix the login bug", anchor, window, cx));
    assert_eq!(focused(cx, &workspace), 2);
    let note = cx.update(|cx| workspace.read(cx).panes[&2].note.as_ref().map(|note| note.bad));
    assert_eq!(note, Some(true));
}

#[gpui_kit::test]
fn a_thread_that_is_open_as_the_agents_own_screen_cannot_show_a_passage_and_the_pane_says_so(cx: &mut TestAppContext) {
    let home = TestHome::new("quote-screen");
    let (_guard, handle, workspace) = window_of(cx, &home, &[(1, "claude"), (2, "claude")], false);
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.resumes("an-open-screen".to_string()));
    });
    run(cx, handle, &workspace, |ws, window, cx| ws.focus_pane(2, window, cx));
    press(cx, handle, &workspace, "an-open-screen", anchor_of(&SAID, "The token is old."));
    assert_eq!(focused(cx, &workspace), 2, "the keyboard stays where it was");
    let note = cx.update(|cx| workspace.read(cx).panes[&2].note.as_ref().map(|note| note.bad));
    assert_eq!(note, Some(true));
}

#[test]
fn a_passage_that_waits_for_a_pane_is_taken_once_by_that_pane_and_a_later_wish_takes_the_place_of_an_earlier_one() {
    let mut goto = super::goto::Goto::new(&[]);
    let wanted = anchor_of(&SAID, "It worked on Monday.");
    goto.passage_waits(5, wanted.clone(), "Fix the login bug".to_string());
    assert!(goto.take_passage(6).is_none(), "another pane has none waiting");
    let (taken, name) = goto.take_passage(5).expect("the pane that was opened for it");
    assert_eq!((*taken, name.as_str()), (*wanted, "Fix the login bug"));
    assert!(goto.take_passage(5).is_none(), "it is taken once");
    goto.passage_waits(5, anchor_of(&SAID, "The token is old."), "First".to_string());
    goto.passage_waits(5, anchor_of(&SAID, "I renewed it."), "Second".to_string());
    assert_eq!(goto.take_passage(5).map(|(_, name)| name).as_deref(), Some("Second"), "the one that was pressed last is the one that is shown");
    assert!(goto.take_passage(5).is_none());
}
