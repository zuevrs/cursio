//! The state of a Thread whose launcher `npx` is not there, as `States::line` says it (b1905, the Windows PC). Claude Code, Codex and pi go through an npm adapter that a line with `npx`
//! starts; where there is no Node.js the pane's command ends with 127 and the Thread was told `Claude Code is not installed` in its state, though its card said that Node.js was not found
//! (`node_words_tests`): the agent may well be installed, and it is Node.js that a person is to get. The state says the sentence of the first screen as the card does.

use super::ended::{Ended, Why};
use super::window_tests::room_of;
use crate::welcome::plan;
use gpui_kit::TestAppContext;

/// What a restart starts a Thread of Claude Code with, as the pane keeps it.
const RESUMED: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" --resume sess-1 -- npx -y @agentclientprotocol/claude-agent-acp";

#[gpui_kit::test]
fn the_state_of_a_thread_whose_npx_is_not_there_says_that_node_js_was_not_found_in_the_words_of_the_first_screen(cx: &mut TestAppContext) {
    // The pane's program never said a word, and its shell says 127: the command was not found.
    let room = room_of(cx, true, Vec::new());
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, cx| {
            terminal.started_as(RESUMED);
            terminal.command_over(Some(127), cx);
        });
    });
    cx.update(|cx| {
        assert_eq!(room.terminal.read(cx).ended(), Some(Ended { code: Some(127), why: Why::NotInstalled }));
        assert_eq!(room.states.read(cx).line(cx), format!("ended: {}", plan::node_words(&["Claude Code"])), "the words of the first screen, as the card of the Thread has them");
    });
}
