//! A Computer's window brings an agent back under the rule that the person chose for that agent (`vendors::restart_words::Rule`): the words of its start line that widen it stay out unless the
//! rule says to keep them, the pane says which were left out, and the pane keeps the whole line for the next restart. No agent runs: the panes are stand-ins whose session is closed.

use super::*;
use crate::config::AgentStart;
use crate::vendors::restart_words::Rule;

const LINE: &str = "claude --dangerously-skip-permissions --model opus";

/// The record of Claude Code on its own screen in a session it reported, started with `LINE`.
fn claude_started_with_the_line() -> SavedAgent {
    SavedAgent { command: Some(LINE.to_string()), ..saved(Product::Claude, "Claude Code", Some("sess-screen-1"), false) }
}

/// What a restart types for that record when it keeps `kept` of the line's own flags.
fn typed_with(kept: &[&str]) -> String {
    format!("{}\r", Product::Claude.resume_with_args("sess-screen-1", kept).expect("claude goes back to a session"))
}

/// The window of the Computer that has the record of Claude Code in its first pane, given the rule of Claude Code before the Computer answers (none: what an agent has until the person says
/// another), and the Computer's answer: it has `claude`.
fn answered_under(cx: &mut TestAppContext, rule: Option<Rule>) -> Scene {
    let (guard, handle, ws) = restored(cx, layout(&[(10, Some(claude_started_with_the_line())), (11, None)]), Given::default());
    if let Some(rule) = rule {
        handle
            .update(cx, |_, _, cx| {
                ws.update(cx, |ws, _| {
                    ws.config.agent_start.insert("claude".to_string(), AgentStart { resume: Some(rule.key().to_string()), ..AgentStart::default() });
                })
            })
            .expect("the window is open");
    }
    told(cx, handle, &ws, Some(&["claude"]));
    (guard, handle, ws)
}

/// The line that the first pane keeps for the layout, and the line that it was started with.
fn lines_of_the_first_pane(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (Option<String>, Option<String>) {
    let terminal = terminal_at(cx, ws, 0);
    cx.update(|cx| (terminal.read(cx).record_line().map(str::to_string), terminal.read(cx).initial_command().map(str::to_string)))
}

#[gpui_kit::test]
fn a_computer_brings_an_agent_back_without_the_word_that_widens_it_and_says_which(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = answered_under(cx, None);
    assert_eq!(started_with(cx, &ws), [Some(typed_with(&["--model", "opus"])), None], "the model comes back and the word that raises the agent does not");
    let screen = screens(cx, &ws).swap_remove(0);
    assert!(screen.contains("--dangerously-skip-permissions"), "the pane says which flag was left out: {screen}");
    assert!(!screen.contains("--model"), "and no other flag of the line: {screen}");
    let (kept, _) = lines_of_the_first_pane(cx, &ws);
    assert_eq!(kept.as_deref(), Some(LINE), "the pane keeps the whole line, so that the next layout still has the word and a later restart under another rule brings it back");
}

#[gpui_kit::test]
fn a_computer_brings_every_word_back_where_the_person_said_same(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = answered_under(cx, Some(Rule::Same));
    assert_eq!(started_with(cx, &ws), [Some(typed_with(&["--dangerously-skip-permissions", "--model", "opus"])), None], "as it was before there was a rule");
    assert!(!screens(cx, &ws)[0].contains("--dangerously-skip-permissions"), "nothing was left out, so nothing is said of it");
    let (kept, started) = lines_of_the_first_pane(cx, &ws);
    assert_eq!(kept, started, "and the line that the pane keeps is the one that it was started with");
}

#[gpui_kit::test]
fn a_computer_brings_the_session_alone_back_where_the_person_said_plain(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = answered_under(cx, Some(Rule::Plain));
    assert_eq!(started_with(cx, &ws), [Some(typed_with(&[])), None], "no flag of the line comes back");
}
