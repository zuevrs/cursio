//! A screen agent that is only starting up again after a restart (`Terminal::mark_resuming`: the word `Resuming` that the window makes for it and keeps until the program
//! speaks) has said nothing yet, so it has no turn to break off. The press of the switch (Show Thread) in those seconds goes through at once and does not ask whether to break
//! the agent off (`Workspace::switch_of`). An agent that has said it is at work is still asked about (`switch_back_tests`). The panes are stand-ins: nothing is started.

use super::switch_back_tests::{command_of, scene, thread_command, with};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_screen_that_is_starting_up_again_is_no_turn_so_the_press_goes_through_and_asks_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 50, crate::agents::Form::Terminal, "starting-again", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        // What a pane is given when the window starts its agent again after a restart: the word `Resuming`, a number of the window's own (0), and "at work" as its state.
        ws.panes[&50].terminal.update(cx, |terminal, cx| terminal.mark_resuming("Claude Code", Some("starting-again".to_string()), false, cx));
        let said = ws.panes[&50].terminal.read(cx).status.clone().expect("the pane says Resuming");
        assert!(said.serial == 0 && matches!(said.state, crate::wire::AgentState::Working), "the window's own word for it: {:?}", said.message);

        ws.switch_form_with(50, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        assert_ne!(opening, 50, "the first press goes through: there is no turn to break off");
        assert_eq!(ws.panes[&opening].note.as_ref().map(|note| note.text.clone()), None, "and nothing was asked");
        assert_eq!(command_of(ws, opening, cx), thread_command("starting-again"));
    });
}
