//! Why a pane waits for the person, as the tab says it (`build105_rex_p2a`, t2): a program that reads a password makes its tab say `Needs you: a
//! password` under its name in the sidebar and in the card of the tab; an agent that needs the person says `an answer` or `a permission` where it
//! has said no more than that, and keeps its own words where it has said what it asks; and all of it is as it was when the program stops
//! asking, when the pane is gone, and for a program that is at work, whose box for words must never be the place for a password.

use super::*;
use crate::reason::Reason;
use crate::wire::{AgentState, PaneStatus};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const PANE: PaneId = 71;

/// How a hook-fed agent stands: `state`, and what it does now, when the test says.
fn stands(state: AgentState, now: Option<crate::activity::Now>) -> PaneStatus {
    PaneStatus {
        state,
        message: None,
        serial: 1,
        task: None,
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: now.map(|now| crate::activity::Doing { now: Some(now), ..Default::default() }),
    }
}

/// A window with one tab of one stand-in pane: a shell, until a test says an agent is in it.
fn one_pane(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[PANE], "build", window, cx);
        ws
    })
}

/// The server says whether the program of the pane waits for a password.
fn password(cx: &mut TestAppContext, workspace: &Entity<Workspace>, waits: bool) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&PANE].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears_password(waits, cx));
    });
}

/// An agent says how it stands in the pane, or none says nothing and the pane is a shell again.
fn agent(cx: &mut TestAppContext, workspace: &Entity<Workspace>, status: Option<PaneStatus>) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&PANE].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.status = status);
    });
}

/// What the sidebar says of the tab: its row.
fn row(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> crate::sidebar::Row {
    cx.update(|cx| workspace.read(cx).sidebar_rows(cx).remove(0))
}

/// What the card of the tab says of how it stands: the line in its tone, and whether it has the buttons that go to a question.
fn card(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (Option<(String, facts::Tone)>, bool) {
    cx.update(|cx| {
        let workspace = workspace.read(cx);
        let state = workspace.card_state(workspace.tabs[0].id, cx).expect("the tab is there");
        (state.line, state.asks)
    })
}

/// What the tab's own strip says of the pane (`Badge::said`).
fn said(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| {
        let workspace = workspace.read(cx);
        let leaves = workspace.float.panes(&workspace.tabs[0]);
        workspace.badges(&leaves, &workspace.agents(cx)).remove(0).said
    })
}

fn key(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> rail::Key {
    cx.update(|cx| (workspace.read(cx).machine.clone(), PANE))
}

#[gpui_kit::test]
fn a_shell_that_waits_for_a_password_says_so_in_its_row_and_its_card_and_is_as_it_was_when_the_program_stops_asking(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = one_pane(cx);
    let key = key(cx, &workspace);

    // A shell at rest says nothing of waiting: its row has the place it is in, and its card has no line.
    let rest = row(cx, &workspace);
    assert_eq!(rest.look, rail::Look::Idle);
    assert_eq!(card(cx, &workspace), (None, false), "a shell at rest has no line of how it stands");
    assert_eq!(said(cx, &workspace), "Shell");

    // `sudo` reads a line with its echo off: the tab needs the person, and says what for. It is no agent, so it is not on the rail.
    password(cx, &workspace, true);
    let waiting = row(cx, &workspace);
    assert_eq!(waiting.look, rail::Look::Waiting);
    assert_eq!(waiting.second, "Needs you: a password");
    assert_eq!(waiting.agents, 0, "the row is a shell's still");
    assert_eq!(
        card(cx, &workspace),
        (Some(("Needs you: a password".to_string(), facts::Tone::Waiting)), false),
        "the card says it in the colour of waiting, and has no Answer: a password is given in the pane"
    );
    assert_eq!(said(cx, &workspace), "Shell \u{b7} Needs you: a password");
    assert_eq!(rail::reason_of(&key), Some(Reason::Password));
    assert_eq!(cx.update(|cx| workspace.read(cx).agents(cx).len()), 0, "a shell is not an agent");

    // The program takes the password and goes on: the tab is what it was, to the letter.
    password(cx, &workspace, false);
    let after = row(cx, &workspace);
    assert_eq!((after.look, after.second.as_str()), (rest.look, rest.second.as_str()));
    assert_eq!(card(cx, &workspace), (None, false));
    assert_eq!(said(cx, &workspace), "Shell");
    assert_eq!(rail::reason_of(&key), None, "a program that stops asking at once leaves no reason behind");

    // A pane that goes while it waits takes its reason with it.
    password(cx, &workspace, true);
    row(cx, &workspace);
    assert_eq!(rail::reason_of(&key), Some(Reason::Password));
    // The pane is taken out and put back inside ONE update: the window draws every pane its tab has, so a frame between the two would
    // find a pane that is not there and panic in `render_pane` (it did, in the first run of this test), and that is no part of what is tested.
    cx.update(|cx| {
        workspace.update(cx, |workspace, cx| {
            let pane = workspace.panes.remove(&PANE).expect("the pane is there");
            workspace.agents(cx);
            workspace.panes.insert(PANE, pane);
        });
    });
    assert_eq!(rail::reason_of(&key), None, "a closed pane is no reason for anything");
}

#[gpui_kit::test]
fn a_reason_that_changes_is_news_to_the_rail_and_one_that_does_not_is_not(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = one_pane(cx);
    let before = rail::doings_version();
    password(cx, &workspace, true);
    row(cx, &workspace);
    let told = rail::doings_version();
    assert_ne!(told, before, "the reason came: the rail is drawn again");
    row(cx, &workspace);
    row(cx, &workspace);
    assert_eq!(rail::doings_version(), told, "looked at again and the same: nothing to draw");
    password(cx, &workspace, false);
    row(cx, &workspace);
    assert_ne!(rail::doings_version(), told, "the reason went: that is news too");
}

#[gpui_kit::test]
fn an_agent_that_needs_the_person_and_has_said_no_more_says_what_for_and_one_that_has_said_what_it_asks_keeps_its_words(cx: &mut TestAppContext) {
    use crate::activity::Now;
    let (_guard, _handle, workspace) = one_pane(cx);
    let key = key(cx, &workspace);

    // It asks a question and says nothing of it: an answer.
    agent(cx, &workspace, Some(stands(AgentState::Waiting, Some(Now::Asks(String::new())))));
    assert_eq!(row(cx, &workspace).second, "Needs you: an answer");
    assert_eq!(card(cx, &workspace).0, Some(("Needs you: an answer".to_string(), facts::Tone::Waiting)));
    assert!(card(cx, &workspace).1, "an agent's question has its buttons");
    assert!(said(cx, &workspace).ends_with(" \u{b7} Needs you: an answer"), "{}", said(cx, &workspace));

    // Its ask to be let do something is a permission: the rail's word says so, as it has no words but the one.
    agent(cx, &workspace, Some(stands(AgentState::Waiting, Some(Now::Approval("run cargo test".to_string())))));
    let told = cx.update(|cx| workspace.read(cx).agents(cx).remove(0).told_word(24));
    assert_eq!(told, "Needs you: a permission");
    assert_eq!(rail::reason_of(&key), Some(Reason::Permission));
    // The row and the card have what it means to do, which is more than what kind of ask it is, and keep it.
    assert_eq!(row(cx, &workspace).second, "Needs approval: run cargo test");
    assert_eq!(card(cx, &workspace).0, Some(("Needs approval: run cargo test".to_string(), facts::Tone::Waiting)));

    // What it asks, whole and in any letters, is what the tab says.
    let question = "Which \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} caf\u{e9} \u{1f1f7}\u{1f1fa} \u{5e9}\u{5dc}\u{5d5}\u{5dd}?";
    agent(cx, &workspace, Some(stands(AgentState::Waiting, Some(Now::Asks(question.to_string())))));
    assert_eq!(row(cx, &workspace).second, format!("Needs you: {question}"));
    assert_eq!(card(cx, &workspace).0, Some((format!("Needs you: {question}"), facts::Tone::Waiting)));

    // An agent that waits for nobody says nothing of waiting, and a reason that is not known is not made up.
    agent(cx, &workspace, Some(stands(AgentState::Waiting, None)));
    assert_eq!(row(cx, &workspace).second, "Needs you", "nothing says what for");
    assert_eq!(rail::reason_of(&key), None);
    agent(cx, &workspace, Some(stands(AgentState::Working, Some(Now::Thinking))));
    assert_eq!(row(cx, &workspace).second, "Thinking");
    assert_eq!(rail::reason_of(&key), None);
}

#[gpui_kit::test]
fn a_prompt_that_is_a_password_and_an_ask_is_a_password_and_an_agent_at_work_is_never_made_to_wait_for_one(cx: &mut TestAppContext) {
    use crate::activity::Now;
    let (_guard, _handle, workspace) = one_pane(cx);
    let key = key(cx, &workspace);

    // Both at once: the program reads a password while an ask stands over it. The password is what the person is waited for, and every
    // place says so: the ask cannot be answered before it is given.
    agent(cx, &workspace, Some(stands(AgentState::Waiting, Some(Now::Approval("run git push".to_string())))));
    assert_eq!(row(cx, &workspace).second, "Needs approval: run git push", "the ask alone is told in its own words");
    password(cx, &workspace, true);
    assert_eq!(row(cx, &workspace).second, "Needs you: a password");
    assert_eq!(rail::reason_of(&key), Some(Reason::Password));
    assert_eq!(card(cx, &workspace).0, Some(("Needs you: a password".to_string(), facts::Tone::Waiting)));
    assert!(said(cx, &workspace).ends_with(" \u{b7} Needs you: a password"), "{}", said(cx, &workspace));
    let told = cx.update(|cx| workspace.read(cx).agents(cx).remove(0).told_word(24));
    assert_eq!(told, "Needs you: a password");
    assert!(!card(cx, &workspace).1, "no button of a card answers a password");

    // An agent that is at work while the program under it reads a password is still at work: the rail's box for words is for an agent that
    // waits, and what is typed into it must never be a password. It is told in no row.
    agent(cx, &workspace, Some(stands(AgentState::Working, Some(Now::Thinking))));
    let at_work = row(cx, &workspace);
    assert_eq!(at_work.look, rail::Look::Working);
    assert_eq!(at_work.second, "Thinking");
    assert_eq!(cx.update(|cx| workspace.read(cx).agents(cx).remove(0).look), rail::Look::Working);
    assert!(!card(cx, &workspace).1);
    assert!(!said(cx, &workspace).contains("password"), "{}", said(cx, &workspace));

    // The program stops asking at once: all of it is as it was.
    password(cx, &workspace, false);
    agent(cx, &workspace, Some(stands(AgentState::Waiting, Some(Now::Approval(String::new())))));
    row(cx, &workspace);
    assert_eq!(rail::reason_of(&key), Some(Reason::Permission), "the ask is the reason again once the password is given");
}
