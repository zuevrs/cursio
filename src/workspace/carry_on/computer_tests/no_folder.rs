//! A pane that does not know its folder (the layout named none, and its shell has not said one) and the record of the agent that was in it. The palette's `Resume agents of the last session` brings
//! the agent back in that pane, where its shell began, as a window does that has the setting on; it never drops the record. A Computer's window starts nothing on a guess of the folder, and keeps the
//! record for the next time. No agent runs: the panes are stand-ins whose session is closed.

use super::*;

/// The window of this Mac that restores `state` with the setting that brings agents back by themselves off, so that the records wait for the palette's command.
fn restored_here(cx: &mut TestAppContext, state: State) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.resume_agents = false;
        ws.found = ["claude", "codex", "omp"].into_iter().map(str::to_string).collect();
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    })
}

/// A layout of one pane, number 10, that the layout gives no folder, with the record of an agent that was in it.
fn without_a_folder() -> State {
    let mut state = layout(&[(10, Some(saved(Product::Claude, "Claude Code", Some("sess-screen-1"), false)))]);
    state.tabs[0].root = NodeState::Leaf { pane: 10, cwd: None };
    state
}

#[gpui_kit::test]
fn a_pane_with_no_folder_gets_its_agent_back_from_the_palette_and_its_record_is_not_dropped(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = restored_here(cx, without_a_folder());
    let terminal = terminal_at(cx, &ws, 0);
    assert!(cx.update(|cx| terminal.read(cx).cwd.is_none()), "the pane does not know its folder");
    assert_eq!(started_with(cx, &ws), [None], "with the setting off nothing comes back by itself");
    assert_eq!(waiting(cx, &ws), 1, "and the record waits for the person");
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.resume_last_session_agents(window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(started_with(cx, &ws), [Some(screen_line(Product::Claude, "sess-screen-1"))], "the agent is started back to its session, where the pane's shell began");
}

#[gpui_kit::test]
fn a_computer_keeps_the_record_of_a_pane_with_no_folder_and_starts_nothing_on_a_guess(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = restored(cx, without_a_folder(), Given { resume_agents: false, ..Given::default() });
    assert_eq!(waiting(cx, &ws), 1, "the record waits for the person");
    // The Computer says that it has the program, as the palette's command is answered.
    told(cx, handle, &ws, Some(&["claude"]));
    assert_eq!(started_with(cx, &ws), [None], "a folder that is not known is not guessed at on a Computer's disk");
    assert_eq!(waiting(cx, &ws), 1, "and the record is still there for the next time");
}
