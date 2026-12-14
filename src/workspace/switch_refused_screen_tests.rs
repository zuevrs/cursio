//! The screen of an agent whose turn was refused is not at work (his A1132b).
//!
//! Antigravity's hooks say it works when a turn begins (`PreInvocation`). A turn that its account was refused prints the program's own words on the screen and the program goes
//! back to its prompt; whether a `Stop` hook comes after that was not seen. Where none does the pane stays at Work, and `Show Thread` asked first (`switch_form_with`: one quiet
//! line in the foot corner of the pane, far from the head where the pointer is). The person did not see the ask, pressed again some time later and found the ask gone, and was left on a screen
//! that said it was not eligible, with no way back that he could find.
//!
//! The screen is a stand-in for the one that was seen (`testkit::antigravity_screen`: its refusal is the real line, its header and prompt are the stand-in's own), the hook is the card's own
//! (`vendors::antigravity::antigravity`) fed by hand with what came before the refusal, and nothing is run.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{self, window};
use super::switch_back_tests::{at_work, focused};
use super::switch_unwritten_tests::{Scene, command_of, folder, goes_back_to, note_of, screen_is_up, session_of, stand_in, with};
use super::*;
use crate::sessions::Product;
use crate::testkit::antigravity_screen::{self, IDLE_LINES, LINES};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::TestAppContext;
use std::path::Path;

/// What the card's hook says of the first thing that came before the refusal: the turn began. It is told in the pane as the server tells it (`at_work`).
fn the_hook_says_a_turn_began(terminal: &mut crate::terminal::Terminal, session: &str) {
    let payload = serde_json::json!({"hookEventName": "PreInvocation", "conversationId": session, "invocationNum": 0, "lastUserInput": "hello"});
    let told = match crate::vendors::antigravity::antigravity(&payload) {
        crate::hooks::Verdict::Say(told) => told,
        other => panic!("the first invocation of a turn says that it works: {other:?}"),
    };
    assert_eq!(told.state, Some(crate::wire::AgentState::Working), "the card's hook says Working at the start of a turn");
    at_work(terminal, "Antigravity", session);
    terminal.status.as_mut().expect("the status").task = told.task;
}

/// A window with one tab and one pane, `pane`: the screen of Antigravity, begun to go back to `session`, with `lines` drawn on it and the card's hook having said that a turn began and
/// nothing after it. Nothing of it is run; the screen has printed for as long as `quiet` says it was last.
fn screen_with(cx: &mut TestAppContext, pane: PaneId, lines: &[&str], quiet: Duration, session: &str, root: &Path) -> Scene {
    let (session, root, bytes) = (session.to_string(), root.to_path_buf(), antigravity_screen::bytes_of(lines));
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: Product::Antigravity.name().to_string(), command: stand_in(Product::Antigravity) });
        tab_of(&mut ws, &[pane], "work", window, cx);
        ws.active = 0;
        screen_is_up(&ws, pane, Product::Antigravity.key(), &root, cx);
        ws.panes[&pane].terminal.update(cx, |terminal, _| {
            Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), &bytes);
            terminal.resumes(session.clone());
            the_hook_says_a_turn_began(terminal, &session);
            terminal.age(quiet);
        });
        ws
    })
}

#[gpui_kit::test]
fn screen_that_refused_goes_back(cx: &mut TestAppContext) {
    let dir = folder("refused-screen");
    let (root, session) = (dir.join("project"), session_of(Product::Antigravity));
    let (_guard, handle, workspace) = screen_with(cx, 90, &LINES[..], Duration::from_secs(10), &session, &root);
    cx.run_until_parked();
    with(cx, handle, &workspace, |ws, window, cx| {
        assert!(
            ws.switch_of(90, cx).is_some_and(|switch| switch.working && switch.from == Form::Terminal),
            "the hooks of the pane say that a turn is at work, which is what the refusal came after"
        );
        // The line is longer than the pane is wide, so it stands in two rows of the grid, and the card finds it all the same.
        let screen = ws.panes[&90].terminal.read(cx).screen_text();
        assert!(crate::vendors::antigravity::refused_on_screen(&screen), "the screen carries the refusal that the card knows: {screen:?}");
        ws.switch_form_with(90, None, false, window, cx);
        let back = ws.tabs[0].focused;
        assert_ne!(back, 90, "the first press of Show Thread goes back, and does not ask about a turn that was refused: the pane said {:?}", ws.panes.get(&90).and_then(|_| note_of(ws, 90)));
        assert!(goes_back_to(&command_of(ws, back, cx), &session), "the Thread opens in the session the screen was in: {:?}", command_of(ws, back, cx));
        assert_eq!(ws.panes[&back].terminal.read(cx).session(), Some(session.as_str()), "the Thread is told which session it is in");
    });
}

/// The same screen, pressed as a hand presses it: the control on its head, once. The Thread is there at the first press, with no ask before it.
#[gpui_kit::test]
fn the_control_on_the_screen_that_refused_is_pressed_once_and_the_thread_comes_back(cx: &mut TestAppContext) {
    let dir = folder("refused-screen-control");
    let (root, session) = (dir.join("project"), session_of(Product::Antigravity));
    let (_guard, handle, workspace) = screen_with(cx, 95, &LINES[..], Duration::from_secs(10), &session, &root);
    popover_kit::click(cx, handle, "pane-", "pane-chat-95");
    let back = focused(cx, &workspace);
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert_ne!(back, 95, "the first press of the control goes back and does not ask about a turn that was refused: the pane said {:?}", ws.panes.get(&95).and_then(|_| note_of(ws, 95)));
        assert!(goes_back_to(&command_of(ws, back, cx), &session), "the Thread opens in the session the screen was in: {:?}", command_of(ws, back, cx));
    });
    let _ = std::fs::remove_dir_all(&dir);
}

/// A screen that is at work is still asked about, as it was: the one that shows no refusal, and the one that shows it above a turn that is printing now.
#[gpui_kit::test]
fn a_screen_that_shows_no_refusal_or_is_printing_still_asks_before_it_breaks_the_turn_off(cx: &mut TestAppContext) {
    let cases: [(&str, &[&str], Duration); 2] = [("quiet and no refusal", &IDLE_LINES[..], Duration::from_secs(10)), ("a refusal above and printing now", &LINES[..], Duration::ZERO)];
    for (n, (case, lines, quiet)) in cases.into_iter().enumerate() {
        let dir = folder(&format!("refused-screen-asks-{n}"));
        let (root, session) = (dir.join("project"), session_of(Product::Antigravity));
        let pane = 91 + n as PaneId;
        let (_guard, handle, workspace) = screen_with(cx, pane, lines, quiet, &session, &root);
        cx.run_until_parked();
        with(cx, handle, &workspace, |ws, window, cx| {
            ws.switch_form_with(pane, None, false, window, cx);
            assert_eq!(ws.tabs[0].focused, pane, "{case}: the first press only asks");
            let note = note_of(ws, pane).unwrap_or_default();
            assert!(note.contains(Product::Antigravity.name()), "{case}: the ask names the agent: {note:?}");
            ws.switching.age_for_test(Duration::from_secs(1));
            ws.switch_form_with(pane, None, false, window, cx);
            assert_ne!(ws.tabs[0].focused, pane, "{case}: the second press breaks the turn off and goes back");
        });
    }
}
