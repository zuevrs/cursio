//! The state of a Thread whose launcher `npx` is not there, as `States::line` says it (b1905, the Windows PC). Claude Code, Codex and pi go through an npm adapter that a line with `npx`
//! starts; where there is no Node.js the pane's command ends with 127 and the Thread was told `Claude Code is not installed` in its state, though its card said that Node.js was not found
//! (`node_words_tests`): the agent may well be installed, and it is Node.js that a person is to get. The state says the sentence of the first screen as the card does.

use super::ended::{Ended, Why, ended_line};
use crate::chat::Event;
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

/// What a Thread that came up holds when its program ended after its launcher found no Node.js: the engine's note of the code, and what the program printed.
fn ended_for_want_of_node(who: &str) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::Note { text: "the agent ended (exit code 127)".into(), bad: true },
        Event::Note { text: "env: node: No such file or directory".into(), bad: false },
        Event::Over,
    ]
}

#[gpui_kit::test]
fn the_state_of_a_thread_that_ended_with_127_after_the_program_printed_that_it_found_no_node_js_says_so_as_its_band_does(cx: &mut TestAppContext) {
    let room = room_of(cx, true, ended_for_want_of_node("Gemini CLI"));
    cx.update(|cx| {
        assert_eq!(room.terminal.read(cx).ended(), Some(Ended { code: Some(127), why: Why::Stopped }), "the program ran and was gone: it stopped");
        assert_eq!(room.states.read(cx).line(cx), format!("ended: {}", plan::node_words(&["Gemini CLI"])), "the words of the band, which reads the lines that the program printed");
    });
}

#[gpui_kit::test]
fn the_state_of_a_thread_that_ended_with_127_and_printed_nothing_of_node_js_says_that_it_stopped(cx: &mut TestAppContext) {
    let mut told = ended_for_want_of_node("Gemini CLI");
    told[3] = Event::Note { text: "segmentation fault".into(), bad: false };
    let room = room_of(cx, true, told);
    cx.update(|cx| assert_eq!(room.states.read(cx).line(cx), format!("ended: {}", ended_line("Gemini CLI", Some(127), Why::Stopped))));
}

#[gpui_kit::test]
fn the_state_of_a_thread_whose_program_is_too_old_for_its_start_line_says_so_as_its_band_does(cx: &mut TestAppContext) {
    use crate::adapters::Reason;
    // The card's own start line and the words of a parser that does not know a word of it.
    const OWN: &str = "\"$CURSIO_BIN\" acp --name \"Gemini CLI\" -- gemini --acp";
    let room = room_of(
        cx,
        true,
        vec![
            Event::Reset,
            Event::Hello { who: "Gemini CLI".into(), cwd: "/w".into(), ready: false, session: None },
            Event::Note { text: "the agent ended (exit code 2); the first it printed was: error: unknown option '--acp'".into(), bad: true },
            Event::Over,
        ],
    );
    cx.update(|cx| room.terminal.update(cx, |terminal, _| terminal.started_as(OWN)));
    cx.update(|cx| {
        assert_eq!(room.terminal.read(cx).ended(), Some(Ended { code: Some(2), why: Why::NotReady(Reason::OldProgram) }));
        let line = room.states.read(cx).line(cx);
        assert_eq!(line, format!("ended: {}", ended_line("Gemini CLI", Some(2), Why::NotReady(Reason::OldProgram))), "the words of the band");
        assert!(line.contains("is too old for its Thread"), "{line}");
    });
}
