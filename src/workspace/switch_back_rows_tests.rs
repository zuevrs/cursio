//! A press of the switch that goes back while the other form is still opening (`Workspace::switch_back`) keeps the rows that no file holds. A Thread that went on
//! with another agent has rows above its own session (what the first agent said, the note of the switch), and an agent writes its session file with the
//! first message: where none was sent there is no session to go back to, so the form that the pane goes to holds those rows, and a way back that gave them up
//! would show an empty Thread in place of the one that was left. The panes are stand-ins (`switch_back_tests`): what is read is what the pane was told to hold.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::switch_back_tests::with;
use super::*;
use crate::chat;
use gpui_kit::TestAppContext;

/// What the Thread of Claude Code is configured to be in these tests: a stand-in, never the real agent.
const STAND_IN: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /tmp/standin-claude-acp";

/// A window with one pane, `pane`: a Thread of Claude Code that has no session yet (nothing was sent in it) and one row above it, said by another agent before the
/// conversation went on with this one.
fn thread_with_a_row_above(cx: &mut TestAppContext, pane: PaneId) -> super::switch_back_tests::Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: "Claude Code".to_string(), command: STAND_IN.to_string() });
        tab_of(&mut ws, &[pane], "work", window, cx);
        ws.active = 0;
        ws.panes[&pane].terminal.update(cx, |terminal, cx| {
            terminal.hears(&[chat::Event::Reset, chat::Event::Hello { who: "Claude Code".into(), cwd: "/tmp/project".into(), ready: true, session: None }], cx);
            terminal.chat_put_by(chat::Item::User { text: "Refactor the parser".to_string(), queued: false, files: Vec::new() }, "Alpha", cx);
        });
        ws
    })
}

fn rows_above(ws: &Workspace, pane: PaneId, cx: &gpui_kit::App) -> usize {
    ws.panes[&pane].terminal.read(cx).held_above().map_or(0, |(rows, _, _)| rows.len())
}

#[gpui_kit::test]
fn a_press_that_goes_back_gives_the_thread_the_rows_above_its_session(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = thread_with_a_row_above(cx, 61);
    with(cx, handle, &workspace, |ws, window, cx| {
        assert_eq!(rows_above(ws, 61, cx), 1, "the Thread has the row of the agent before");
        // The Terminal opens anew (there is no session to go back to), and holds the row for the Thread that will come back.
        ws.switch_form_with(61, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        assert_ne!(opening, 61);
        assert_eq!(rows_above(ws, opening, cx), 1, "the screen that begins anew holds the row");
        // The press goes back while it opens: the Thread that takes its place has the row, and is not empty.
        ws.panes.get_mut(&opening).and_then(|pane| pane.switching.as_mut()).expect("the pane is switched").since =
            Instant::now().checked_sub(Duration::from_millis(400)).expect("the clock is older than that");
        ws.switch_form_with(opening, Some(Form::Chat), false, window, cx);
        let back = ws.tabs[0].focused;
        assert_ne!(back, opening, "the pane is replaced");
        assert_eq!(rows_above(ws, back, cx), 1, "the Thread that comes back has the row above its session");
    });
}
