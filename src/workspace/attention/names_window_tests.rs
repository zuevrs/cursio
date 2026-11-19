//! What the system's banner of an end, a failure or a message calls a pane (`Workspace::pane_name`): the agent's own name. A Thread is carried by
//! Cursio's own program, and the name of that program's file is no word that a person knows the agent by: the banner of a Thread's end read
//! `cursio` where the banner of the same Thread's ask read `Claude Code`.
use crate::chat::Event;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_thread_is_called_by_its_agent_and_not_by_the_program_that_carries_it_in_what_the_system_is_told(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[91, 92], "names", window, cx);
        // Neither tab has a name of its own: what a banner says is what the pane is.
        ws.tabs[0].name = None;
        ws
    });
    cx.update(|cx| {
        // A Thread is told from its beginning: a `Hello` that is not preceded by `Reset` is a part of a conversation that the pane asks to hear again.
        let hello = Event::Hello { who: "Claude Code".into(), cwd: "/w/91".into(), ready: true, session: Some("names-91".into()) };
        let thread = workspace.read(cx).panes[&91].terminal.clone();
        thread.update(cx, |terminal, cx| {
            // `cursio acp` is what runs in the pane of a Thread: the program is Cursio's own.
            terminal.process = Some("cursio".to_string());
            terminal.hears(&[Event::Reset, hello], cx);
        });
        let shell = workspace.read(cx).panes[&92].terminal.clone();
        shell.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
    });
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert!(ws.panes[&91].terminal.read(cx).chat().is_some_and(|chat| chat.who == "Claude Code"), "the pane holds a Thread of Claude Code");
        assert_eq!(ws.pane_name(91, cx), "Claude Code", "the Thread says who its agent is, and that is what a banner calls it");
        assert_eq!(ws.pane_name(92, cx), "Claude Code", "an agent that runs in a pane of its own is called by its name, as before");
    });
}
