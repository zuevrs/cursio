//! A start that fails after the window has seen its program in front (the card of a switch to an agent's own screen, `switch_cover`).
//!
//! The session server looks at what is in front of each pane every 700 ms, so a program that is seen in front and then stops at once (`omp` that is
//! asked for a session it does not know, a program that cannot start) stays the pane's process for the window until the next look. In that time its
//! shell has drawn the next prompt and said that the command is over. That was taken for a screen that came up, the card was dropped at that look,
//! and the pane was left as the band of an ended Thread, with a switch that says `Show Thread` and none of the card's words. The panes are stand-ins
//! (`switch_back_tests`): nothing is spawned, the server's look and the shell's word are told to the terminal as they would arrive.

use super::switch_back_tests::{scene, thread_command, with};
use super::switch_unwritten_tests::let_card_in;
use super::*;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_program_that_stopped_at_once_is_a_start_that_failed_while_the_window_still_has_it_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 70, Form::Chat, "stops-at-once", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(70, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        assert_ne!(opening, 70, "the press switched");
        ws.panes[&opening].terminal.update(cx, |terminal, cx| {
            // The pane that took the place keeps the command of the Thread it came from: that is how a program that stops is told as an ended Thread.
            terminal.remember_chat_command(Some(thread_command("stops-at-once")));
            // The server's look found the program in front, and then it stopped. Its shell drew the next prompt on a new line and said that the
            // command is over; the server's next look, which would find the shell in front, has not come.
            terminal.process_is("omp", cx);
            Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), b"\r\ncursio> ");
            terminal.command_over(Some(1), cx);
        });
        assert!(ws.panes[&opening].terminal.read(cx).ended().is_some(), "the pane tells an ended Thread");
        let_card_in(ws, opening, Duration::from_millis(400));
        ws.watch_switch(opening, cx);
        let held = ws.panes[&opening].switching.as_ref().expect("the pane is still switched");
        assert!(held.left.is_none(), "the card stands as the failure of the start: a program that is over is no screen that came up");
    });
}
