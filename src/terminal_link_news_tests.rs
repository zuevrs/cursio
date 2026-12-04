//! What a pane of a Computer tells its window when the link comes back (`fix165_agent_pipes_and_words`, B6; T3 told a turn that ended while its
//! connection was down only when it was looked for). The turn is the agent's, on the Computer: while the link is down it ends or asks, and
//! the window hears nothing. When the link is back the window attaches the pane again and the server says how the agent is NOW (`Reply::Info`
//! with the status, `Server::attach`), which is what these tests say to the pane's terminal, in the order the session says it
//! (`Incoming::Reconnecting`, `Incoming::Reconnected`, `Incoming::Info`). The window is told by the one `TerminalEvent::Status` that a new word
//! makes, and by none for a word that it has: what ended while it was away is news once, and what it was told before the drop is not news
//! again, however many times the link is mended and the server says it.

use super::*;
use crate::theme::{Appearance, Theme};
use crate::wire::{AgentState, PaneStatus};
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::{AppContext as _, Entity, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

/// What the window was told of the agent, one `Status` after another: the state that each word replaced.
type Told = Rc<RefCell<Vec<Option<AgentState>>>>;

/// A terminal that is attached to nothing, and the news that it tells its window.
fn pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>, Told) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(id), palette, cx)));
    session.unregister(id);
    let told: Told = Rc::default();
    cx.update(|cx| {
        let told = told.clone();
        cx.subscribe(&terminal, move |_, event: &TerminalEvent, _| {
            if let TerminalEvent::Status { was } = event {
                told.borrow_mut().push(*was);
            }
        })
        .detach();
    });
    (session, terminal, told)
}

fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, incoming: Incoming) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.handle_events(vec![incoming], cx)));
    cx.run_until_parked();
}

/// What the server says of the pane: the agent in the state, at the count of words that the server has had from it.
fn says(state: AgentState, serial: u64, message: &str) -> Incoming {
    let status = PaneStatus {
        state,
        message: Some(message.to_string()),
        serial,
        task: Some("run the tests".to_string()),
        activity: None,
        agent: Some("Claude Code".to_string()),
        subagents: Vec::new(),
        session: Some("link-news-test".to_string()),
        doing: None,
    };
    Incoming::Info { process: "claude".to_string(), cwd: None, status: Some(status), ports: Vec::new(), password: false }
}

/// The link goes and comes back: the pane hears that it is being mended, and then that it is mended.
fn the_link_is_mended(cx: &mut TestAppContext, terminal: &Entity<Terminal>) {
    hear(cx, terminal, Incoming::Reconnecting);
    hear(cx, terminal, Incoming::Reconnected);
}

fn state_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Option<AgentState> {
    cx.update(|cx| terminal.read(cx).status.as_ref().map(|status| status.state))
}

#[gpui_kit::test]
fn a_turn_that_ended_while_the_link_was_down_is_told_once_when_it_is_back(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal, told) = pane(61, cx);
    hear(cx, &terminal, says(AgentState::Working, 10, ""));
    assert_eq!(*told.borrow(), [None], "the agent began: the window was told of it");

    // The link goes, the agent ends its turn on the Computer, and the window hears nothing: the link coming back is not the end of the turn.
    hear(cx, &terminal, Incoming::Reconnecting);
    hear(cx, &terminal, Incoming::Reconnected);
    assert_eq!(told.borrow().len(), 1, "a mended link says nothing of the agent: {:?}", told.borrow());
    assert_eq!(state_of(cx, &terminal), Some(AgentState::Working), "what was known is kept while the link is down");

    // The server says how it is: one word that ended what was at work.
    hear(cx, &terminal, says(AgentState::Done, 11, "all the tests pass"));
    assert_eq!(*told.borrow(), [None, Some(AgentState::Working)], "the end of the turn is news, once");
    assert_eq!(state_of(cx, &terminal), Some(AgentState::Done));

    // The same word again (a second attach, a second mend): no news.
    hear(cx, &terminal, says(AgentState::Done, 11, "all the tests pass"));
    the_link_is_mended(cx, &terminal);
    hear(cx, &terminal, says(AgentState::Done, 11, "all the tests pass"));
    assert_eq!(told.borrow().len(), 2, "a turn already told is not told again: {:?}", told.borrow());
}

#[gpui_kit::test]
fn a_turn_that_was_told_before_the_drop_is_not_told_again_however_often_the_link_is_mended(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal, told) = pane(62, cx);
    hear(cx, &terminal, says(AgentState::Done, 11, "all the tests pass"));
    assert_eq!(*told.borrow(), [None]);
    for _ in 0..3 {
        the_link_is_mended(cx, &terminal);
        hear(cx, &terminal, says(AgentState::Done, 11, "all the tests pass"));
    }
    assert_eq!(told.borrow().len(), 1, "three mends are no news: {:?}", told.borrow());

    // The person looked at it (it was answered, or typed to): the end of that turn is theirs, and the server's word of it is not news either.
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.acknowledge(cx)));
    cx.run_until_parked();
    let after_look = told.borrow().len();
    the_link_is_mended(cx, &terminal);
    hear(cx, &terminal, says(AgentState::Done, 11, "all the tests pass"));
    assert_eq!(told.borrow().len(), after_look, "a turn that the person moved on from is not told again: {:?}", told.borrow());
    assert_eq!(state_of(cx, &terminal), None);

    // The next turn is news, as it always was.
    hear(cx, &terminal, says(AgentState::Working, 12, ""));
    assert_eq!(told.borrow().len(), after_look + 1);
}

#[gpui_kit::test]
fn an_ask_that_came_while_the_link_was_down_is_told_once_and_not_again_at_the_next_mend(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal, told) = pane(63, cx);
    hear(cx, &terminal, says(AgentState::Working, 20, ""));
    the_link_is_mended(cx, &terminal);
    hear(cx, &terminal, says(AgentState::Waiting, 21, "Allow cargo test?"));
    assert_eq!(*told.borrow(), [None, Some(AgentState::Working)], "the ask is news, once");
    assert_eq!(state_of(cx, &terminal), Some(AgentState::Waiting));

    the_link_is_mended(cx, &terminal);
    hear(cx, &terminal, says(AgentState::Waiting, 21, "Allow cargo test?"));
    assert_eq!(told.borrow().len(), 2, "the same ask, said again after another mend, is no news: {:?}", told.borrow());

    // The answer is given on the Computer's side of the link: the word that follows is news again.
    hear(cx, &terminal, says(AgentState::Working, 22, ""));
    assert_eq!(*told.borrow(), [None, Some(AgentState::Working), Some(AgentState::Waiting)]);
}
