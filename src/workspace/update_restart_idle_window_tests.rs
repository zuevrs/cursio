//! `Update when idle` on the card of an update that is ready (Rex's `client.update.accept_when_idle`, put on the card): the new build is started once no agent of the window is at work or waits for the
//! person's answer, and not before; the card says what it waits for and has `Cancel` while it waits; the person's own keys and clicks, which the palette's `Update when idle` also waits out, do not
//! hold it back, since the person pressed it at the window and a restart that keeps the panes and the agents (`Language::Same`) cuts no turn. The windows are GPUI's test platform on folders of the test's
//! own with no zip and no build in them: a step that is begun stops at once and says why, so nothing here opens a file of the person who runs the tests or starts a program, and the panes are never ended.

use super::popover_kit::click;
use super::update_auto_window_tests::{open, phase, settle};
use super::update_card_tests::{boxes, drawn};
use super::update_window::{Busy, Phase, Quiet, touch, wait_words};
use super::*;
use crate::win_install::says::Language;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::{Entity, TestAppContext};
use std::time::Duration;

const READY: Phase = Phase::Ready(Language::Same);

fn status(state: AgentState) -> PaneStatus {
    PaneStatus {
        state,
        message: Some("Running tests".to_string()),
        serial: 1,
        task: None,
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// The agent of the first pane says that it is in `state`, or that it is in none (it is not at work).
fn agent(cx: &mut TestAppContext, view: &Entity<Workspace>, state: Option<AgentState>) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let pane = ws.panes.get_mut(&1).expect("the first pane of the window");
            pane.terminal.update(cx, |terminal, _| terminal.status = state.map(status));
            cx.notify();
        })
    });
}

/// The wait that the window looks again after (the update that waits for no agent to be at work looks every two seconds).
fn tick(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
}

fn armed(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).update.when_idle.is_some())
}

#[test]
fn the_wait_names_what_holds_it_and_the_question_of_an_agent_comes_before_a_turn() {
    let works = Busy { working: true, ..Busy::default() };
    let asks = Busy { asking: true, ..Busy::default() };
    let both = Busy { working: true, asking: true, ..Busy::default() };
    let lines = [wait_words(works, Quiet::Agents), wait_words(asks, Quiet::Agents), wait_words(Busy::default(), Quiet::Agents), wait_words(Busy::default(), Quiet::Everything)];
    for (at, line) in lines.iter().enumerate() {
        assert!(!line.is_empty());
        for other in &lines[..at] {
            assert_ne!(line, other, "each thing it waits for has its own line");
        }
    }
    assert_eq!(wait_words(both, Quiet::Agents), wait_words(asks, Quiet::Agents), "the question is the wait that only the person can end, so it is the one that is said");
    assert_eq!(wait_words(works, Quiet::Everything), wait_words(works, Quiet::Agents), "an agent at work is said the same whoever asked for the wait");
}

#[test]
fn the_agents_hold_back_a_turn_and_a_question_and_nothing_else() {
    // Mended to the new fact: a fifth reason (review comments that only the window holds) and a sixth (the words of a spoken call that were not sent) stand in `Busy`, and they are the window's and no agent's,
    // so they are not among what the agents hold back here (the card's wait counts them apart: `update_agents_busy`).
    let all = Busy { working: true, asking: true, running: true, touched: true, unsent: true, call: true };
    assert_eq!(all.agents_only(), Busy { working: true, asking: true, ..Busy::default() });
    let others = Busy { running: true, touched: true, ..Busy::default() };
    assert!(others.agents_only().idle(), "a program that an agent left running and the person's keys are no agent at work");
}

// Mended to the new fact: the card gives way to a pane that asks (`update_card_now`: it comes back when the question is answered), so an agent that waits for an answer has no card to offer
// a button from, and the card offers `Update when idle` while an agent is at work. Mended to the newer fact: it is offered while anything holds the start, and what only the windows hold (a program
// in a Terminal, text that was changed and not saved, words that a dictation kept) holds it too (`idle_card_tests.rs`); this window has none of that, so only an agent's work is walked here.
#[gpui_kit::test]
fn the_card_offers_restart_when_idle_only_while_something_holds_the_start_and_gives_way_to_a_pane_that_asks(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "card-offer", "install_updates = false\n", Some(READY), true);
    let all = boxes(cx, handle);
    assert!(drawn(&all, "update-card-update"), "the card of a build that is ready is up: {:?}", all.keys().collect::<Vec<_>>());
    assert!(!drawn(&all, "update-card-idle"), "nothing holds the start (no agent is at work and the windows hold nothing), so Restart to update is the same thing and there is nothing to wait for");
    agent(cx, &view, Some(AgentState::Working));
    let all = boxes(cx, handle);
    assert!(drawn(&all, "update-card-idle"), "{:?}", all.keys().collect::<Vec<_>>());
    assert!(drawn(&all, "update-card-later") && drawn(&all, "update-card-update"), "the two buttons that stay");
    agent(cx, &view, Some(AgentState::Waiting));
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-card-update") && !drawn(&all, "update-card-idle"), "the card gives way to a pane that asks: {:?}", all.keys().collect::<Vec<_>>());
    agent(cx, &view, None);
    let all = boxes(cx, handle);
    assert!(drawn(&all, "update-card-update") && !drawn(&all, "update-card-idle"), "the question is answered and the agent has stopped: the card is back, with nothing to wait for");
}

// Mended to the new fact: the card is not drawn while a pane asks, so the wait is begun while the agent is at work, and the question that comes after holds the build back as a turn does.
#[gpui_kit::test]
fn restart_when_idle_waits_while_an_agent_works_or_asks_and_starts_the_new_build_once_none_does_whoever_is_at_the_keys(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "card-wait", "install_updates = false\n", Some(READY), true);
    agent(cx, &view, Some(AgentState::Working));
    assert!(drawn(&boxes(cx, handle), "update-card-idle"));
    click(cx, handle, "", "update-card-idle");
    assert_eq!(phase(cx, &view), Some(READY), "an agent is at work: nothing is started");
    assert!(armed(cx, &view), "the window looks again for the end of it");
    let all = boxes(cx, handle);
    assert!(drawn(&all, "update-card-cancel"), "the card can be told to stop waiting: {:?}", all.keys().collect::<Vec<_>>());
    assert!(!drawn(&all, "update-card-later") && !drawn(&all, "update-card-idle"), "the first button is Cancel while it waits, and the wait is not asked twice");
    assert!(drawn(&all, "update-card-update"), "Restart to update stays, as the person's word to go now");
    tick(cx);
    assert_eq!(phase(cx, &view), Some(READY), "still at work after a look");
    agent(cx, &view, Some(AgentState::Waiting));
    tick(cx);
    assert_eq!(phase(cx, &view), Some(READY), "an agent that asks the person holds the build back too");
    assert!(armed(cx, &view), "and the window looks again for the end of that");
    // The person is at the keys when the agent stops: what the palette's wait also waits out (a few minutes without a key) does not hold back this one.
    touch();
    agent(cx, &view, None);
    tick(cx);
    settle(cx, handle);
    // The folders of the test hold no build: the step stops and says why. Nothing is started, no pane is ended, and the wait is over.
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "no agent at work: the new build was made current ({:?})", phase(cx, &view));
    assert!(cx.update(|cx| view.read(cx).panes.contains_key(&1)), "the panes are not ended");
    assert!(!armed(cx, &view), "a step that stopped is the person's to press again, so nothing looks any more");
}

#[gpui_kit::test]
fn cancel_ends_the_wait_and_the_card_has_its_buttons_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "card-cancel", "install_updates = false\n", Some(READY), true);
    agent(cx, &view, Some(AgentState::Working));
    assert!(drawn(&boxes(cx, handle), "update-card-idle"));
    click(cx, handle, "", "update-card-idle");
    assert!(armed(cx, &view));
    click(cx, handle, "", "update-card-cancel");
    assert!(!armed(cx, &view), "the wait is let go of");
    let all = boxes(cx, handle);
    assert!(drawn(&all, "update-card-later") && drawn(&all, "update-card-idle") && !drawn(&all, "update-card-cancel"), "{:?}", all.keys().collect::<Vec<_>>());
    // Nothing waits for the agent now: when it stops, the build is not started.
    agent(cx, &view, None);
    tick(cx);
    assert_eq!(phase(cx, &view), Some(READY), "nothing was asked, so nothing is started");
}
