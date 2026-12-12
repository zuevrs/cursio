//! What the rail says of a pane whose agent says nothing and stands at a question on its own screen, as at its first run in a folder it has not met: the question's own words beside its
//! sign that the pane waits (`look_at_silent_agents` reads them off the screen, `agents` hands them to the rail). The windows are GPUI's test platform; a pane is a stand-in whose
//! screen the test draws, and no agent runs.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::rail;
use crate::testkit::steps::with;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// Claude Code's question of a folder, with two numbered offers, as the tests of the first run have it (`vendors::first_run_screens_tests`).
const TRUST: &str = " Do you trust the files in this folder?\r\n\r\n /work/app\r\n\r\n Claude Code may read files in this folder.\r\n\r\n \u{276f} 1. Yes, proceed\r\n   2. No, exit\r\n\r\n Enter to confirm \u{b7} Esc to cancel\r\n";

/// The next page of the same first run: another question, with its own offers.
const NEXT: &str = " Do you want to use the new terminal setup?\r\n\r\n \u{276f} 1. Yes\r\n   2. No\r\n\r\n Enter to confirm \u{b7} Esc to cancel\r\n";

/// A prompt that is ready for the first message and asks nothing.
const READY: &str = " Welcome to the agent\r\n\r\n > \r\n";

/// What clears the screen and puts the cursor home, before the next page is drawn.
const CLEAR: &str = "\u{1b}[2J\u{1b}[H";

/// A window of two tabs, a pane each, whose program in front is an agent that says nothing of how it is.
fn two_silent_panes(cx: &mut TestAppContext) -> Opened {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for id in [1, 2] {
            tab_of(&mut ws, &[id], &format!("pane {id}"), window, cx);
            ws.panes[&id].terminal.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
        }
        ws.active = 0;
        ws
    })
}

/// The program of `pane` prints `text`, as a screen that was cleared and drawn anew.
fn print(cx: &mut TestAppContext, opened: &Opened, pane: PaneId, text: &str) {
    let text = text.to_string();
    with(cx, opened.1, &opened.2, move |ws, _, cx| {
        ws.panes[&pane].terminal.update(cx, |terminal, _| {
            Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), text.as_bytes());
            terminal.print_now();
        });
    });
}

fn look(cx: &mut TestAppContext, opened: &Opened) -> bool {
    cx.update(|cx| opened.2.update(cx, |ws, cx| ws.look_at_silent_agents(cx)))
}

/// The rail's entry for the pane.
fn entry_of(cx: &mut TestAppContext, opened: &Opened, pane: PaneId) -> rail::Agent {
    cx.update(|cx| opened.2.read(cx).agents(cx).into_iter().find(|agent| agent.key.1 == pane).expect("the pane is an agent's"))
}

#[gpui_kit::test]
fn a_silent_agent_at_a_question_of_its_first_run_has_the_question_for_the_rail(cx: &mut TestAppContext) {
    let opened = two_silent_panes(cx);
    print(cx, &opened, 1, TRUST);
    print(cx, &opened, 2, READY);
    assert!(look(cx, &opened), "what the screens show is news to the rail");
    let (asking, ready) = (entry_of(cx, &opened, 1), entry_of(cx, &opened, 2));
    assert_eq!(asking.look, rail::Look::Waiting, "the pane waits at its question");
    assert!(
        asking.message.as_deref().is_some_and(|said| said.contains("trust the files in this folder")),
        "the rail has the question's own words and not the sign alone: {:?}",
        asking.message
    );
    assert_ne!(ready.look, rail::Look::Waiting, "a prompt that asks nothing is not waited at");
    assert_eq!(ready.message, None, "and has no question to say");
}

#[gpui_kit::test]
fn the_question_follows_the_screen_page_by_page_and_goes_when_the_screen_stops_asking(cx: &mut TestAppContext) {
    let opened = two_silent_panes(cx);
    print(cx, &opened, 1, TRUST);
    look(cx, &opened);
    assert!(entry_of(cx, &opened, 1).message.is_some_and(|said| said.contains("trust the files")));
    // The next page asks something else while the pane waits all the same: the rail is told that it changed.
    print(cx, &opened, 1, &format!("{CLEAR}{NEXT}"));
    assert!(look(cx, &opened), "another question on a pane that waits all the while is a change");
    let second = entry_of(cx, &opened, 1);
    assert!(second.message.as_deref().is_some_and(|said| said.contains("new terminal setup")), "the second page's own words: {:?}", second.message);
    // The answer is given and the program is at its prompt: the question is let go of.
    print(cx, &opened, 1, &format!("{CLEAR}{READY}"));
    assert!(look(cx, &opened));
    let ready = entry_of(cx, &opened, 1);
    assert_eq!(ready.message, None, "a screen that asks nothing leaves no question behind");
    assert_ne!(ready.look, rail::Look::Waiting);
}

#[gpui_kit::test]
fn what_an_agent_says_of_its_own_is_not_replaced_by_the_words_of_its_screen(cx: &mut TestAppContext) {
    let opened = two_silent_panes(cx);
    print(cx, &opened, 1, TRUST);
    with(cx, opened.1, &opened.2, |ws, _, cx| {
        ws.panes[&1].terminal.update(cx, |terminal, _| {
            terminal.status = Some(crate::wire::PaneStatus {
                state: crate::wire::AgentState::Waiting,
                message: Some("Allow the build to run?".to_string()),
                serial: 1,
                task: None,
                activity: None,
                agent: Some("Claude Code".to_string()),
                subagents: Vec::new(),
                session: None,
                doing: None,
            });
        });
    });
    look(cx, &opened);
    assert_eq!(entry_of(cx, &opened, 1).message.as_deref(), Some("Allow the build to run?"), "an agent that says how it is is heard, and its screen is not read for words");
}
