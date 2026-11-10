//! The switch pressed again while it is on its way, by the key and by the icon, and what a pane is after a run of presses (`build221`, question 3).
//!
//! A key that is bound to an action reaches the window as the action alone, with none of the key event's `is_held` (`confirm.rs` says it too), so a held `⌃⌘T` came to
//! `switch_form_with` as a row of fresh presses: the first put the Thread in its screen, and the first repeat, a third of a second later when the card was in, went BACK
//! (a second agent was started and the first let go of), and the repeats after it were told that the form was still opening. The icon's second click says it is the second
//! of two (`click_count`); the key now says it by its rhythm, as `Confirm` does for the question of a turn at work. The panes are stand-ins (`switch_back_tests`): what is read
//! is which pane stands in the tab and what it was told to start, never an agent.

use super::switch_back_tests::{command_of, scene, terminal_command, thread_command, with};
use super::switch_unwritten_tests::let_card_in;
use super::*;
use gpui_kit::TestAppContext;

/// How many panes of the window are in `session`: it is never in two agents at once.
fn panes_in(ws: &Workspace, session: &str, cx: &gpui_kit::App) -> usize {
    ws.panes.values().filter(|pane| pane.terminal.read(cx).session() == Some(session)).count()
}

#[gpui_kit::test]
fn a_key_that_is_held_down_does_not_send_the_pane_back_to_the_form_it_left(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 80, Form::Chat, "held-key", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_focused(window, cx);
        let opening = ws.tabs[0].focused;
        assert_ne!(opening, 80, "the first press puts the Thread in its screen");
        assert_eq!(command_of(ws, opening, cx), terminal_command("held-key"));
        // The key repeats after the system's pause (a third of a second and more) and then every few tens of milliseconds, with the card in: none of those is the answer to it.
        for repeat in 0..8_u64 {
            let_card_in(ws, opening, Duration::from_millis(350 + 40 * repeat));
            ws.switch_form_focused(window, cx);
            assert_eq!(ws.tabs[0].focused, opening, "repeat {repeat} of the held key made another pane");
        }
        assert_eq!(ws.panes.len(), 1, "one pane stands in the tab, as before the key was pressed");
        assert_eq!(command_of(ws, opening, cx), terminal_command("held-key"), "and it is still the screen, at the session");
        assert_eq!(panes_in(ws, "held-key", cx), 1, "the session is in one agent");
    });
}

#[gpui_kit::test]
fn a_press_of_the_key_after_a_pause_is_a_press_of_its_own_and_goes_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 81, Form::Chat, "paused-key", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_focused(window, cx);
        let opening = ws.tabs[0].focused;
        assert_ne!(opening, 81);
        // The person lets go, looks at the card, and presses again two seconds later: that is the answer to the card, the way back.
        let_card_in(ws, opening, Duration::from_secs(2));
        ws.switching.age_for_test(Duration::from_secs(2));
        ws.switch_form_focused(window, cx);
        let back = ws.tabs[0].focused;
        assert_ne!(back, opening, "a press after a pause goes back");
        assert!(!ws.panes.contains_key(&opening), "the form that was opening is let go of");
        assert_eq!(command_of(ws, back, cx), thread_command("paused-key"), "the Thread goes back to its session");
        assert_eq!(panes_in(ws, "paused-key", cx), 1);
    });
}

#[gpui_kit::test]
fn a_run_of_presses_while_the_form_opens_never_leaves_two_agents_or_a_pane_nobody_holds(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 82, Form::Chat, "a-run", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        let mut pane: PaneId = 82;
        for press in 0..7 {
            ws.switch_form_with(pane, None, false, window, cx);
            let now = ws.tabs[0].focused;
            // The first press switches, the second goes back, and every press after it is told that the form is still on its way (a form that was opened to go back has no way
            // back of its own): in each of them one pane stands in the tab, and the session is in one agent.
            assert_eq!(now != pane, press < 2, "press {press}: the pane is replaced by the first two presses and by no other");
            assert!(ws.panes.contains_key(&now), "press {press}: the pane that has the keyboard is one that the window holds");
            assert_eq!(ws.panes.len(), 1, "press {press}: one pane stands in the tab");
            assert_eq!(ws.tabs[0].root.leaves(), vec![now], "press {press}: and it is the leaf of the tab");
            assert_eq!(panes_in(ws, "a-run", cx), 1, "press {press}: the session is in one agent");
            let want = if press == 0 { terminal_command("a-run") } else { thread_command("a-run") };
            assert_eq!(command_of(ws, now, cx), want, "press {press}");
            let_card_in(ws, now, Duration::from_millis(400));
            pane = now;
        }
    });
}
