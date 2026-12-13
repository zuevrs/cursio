//! A message that begins with `!` and a command (`!ls`), in the Thread of an agent whose own screen runs such a line at once: it is asked of the agent as `/shell` is, which
//! runs it in its terminal by its own leave. The window runs nothing. Words that only look like it, a line of an agent that runs it itself (omp), a screen that has a `/shell`
//! of its own, and a line of several lines go to the agent as they were typed.

use super::*;
use crate::chat_ui::shell_line::shell_words;

/// What is said to the agent when `text` is sent from the field of a new Thread of `who`, and what the field and the arrow up hold after it.
fn sent_in(who: &str, text: &str, cx: &mut TestAppContext) -> (Vec<String>, String, Vec<String>) {
    let events = vec![Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) }];
    let (guard, handle, _terminal, view) = slash_window(cx, events);
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, text, window, cx)).unwrap();
    let said: Vec<String> = said_so()
        .into_iter()
        .filter_map(|input| match input {
            chat::Input::Say { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    let (field, recalled) = cx
        .update_window(handle, |_, _, cx| {
            let view = view.read(cx);
            (view.draft(cx), view.recall.said.iter().map(|said| said.text.clone()).collect::<Vec<_>>())
        })
        .unwrap();
    drop(guard);
    (said, field, recalled)
}

#[gpui_kit::test]
fn a_line_that_begins_with_a_bang_is_asked_of_claude_code_as_shell_is_and_the_arrow_up_brings_it_back(cx: &mut TestAppContext) {
    let (said, field, recalled) = sent_in("Claude", "!ls -la", cx);
    assert_eq!(said, [shell_words("ls -la")], "the agent is asked to run the line, in the block that /shell has");
    assert_eq!(field, "", "the field is emptied, as for a command that was run");
    assert_eq!(recalled, ["!ls -la"], "and the arrow up brings back what was typed");
}

#[gpui_kit::test]
fn the_same_is_so_in_a_thread_of_codex(cx: &mut TestAppContext) {
    let (said, ..) = sent_in("Codex", "!git status", cx);
    assert_eq!(said, [shell_words("git status")]);
}

#[gpui_kit::test]
fn the_same_is_so_in_a_thread_of_opencode_and_in_one_of_pi_whose_screens_run_such_a_line_at_once(cx: &mut TestAppContext) {
    for who in ["OpenCode", "pi"] {
        let (said, field, recalled) = sent_in(who, "!git status", cx);
        assert_eq!(said, [shell_words("git status")], "{who}: the agent is asked to run the line, in the block that /shell has");
        assert_eq!(field, "", "{who}: the field is emptied, as for a command that was run");
        assert_eq!(recalled, ["!git status"], "{who}: and the arrow up brings back what was typed");
        // A first word that is not a blank is the command, as the agent's own screen takes it; the other marks are words.
        let (said, ..) = sent_in(who, "!important thing", cx);
        assert_eq!(said, [shell_words("important thing")], "{who}");
        for words in ["! ls", "!", "!!", "!!ls", "wow! ls", "ls!"] {
            let (said, ..) = sent_in(who, words, cx);
            assert_eq!(said, [words], "{who}: {words:?} is words");
        }
        let (said, ..) = sent_in(who, "!ls\nand then more", cx);
        assert_eq!(said, ["!ls\nand then more"], "{who}: a message of several lines is words for the agent");
    }
}

#[gpui_kit::test]
fn words_that_only_look_like_a_command_go_to_the_agent_as_they_were_typed(cx: &mut TestAppContext) {
    for words in ["! ls", "!!", "wow! ls", "!"] {
        let (said, ..) = sent_in("Claude", words, cx);
        assert_eq!(said, [words], "{words:?} is words");
    }
    let (said, ..) = sent_in("Claude", "!ls\nand then more", cx);
    assert_eq!(said, ["!ls\nand then more"], "a message of several lines is words for the agent");
}

#[gpui_kit::test]
fn omp_runs_such_a_line_itself_and_an_agent_with_a_shell_of_its_own_keeps_the_words(cx: &mut TestAppContext) {
    let (said, ..) = sent_in("omp", "!ls", cx);
    assert_eq!(said, ["!ls"], "omp's own screen runs it and its adapter takes it as typed");
    let (said, ..) = sent_in("Cursor Agent", "!ls", cx);
    assert_eq!(said, ["!ls"], "the screen of Cursor Agent has a /shell of its own");
}
