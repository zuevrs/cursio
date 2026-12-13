//! The permission that a real Antigravity 1.5.14 asked before it ran `sleep 25` (`captures/antigravity-1.5.14-command-permission-second-prompt`, line 11): the call is `run_command`, kind `execute`,
//! titled by the command, and the command is in `rawInput.CommandLine`, with a capital as the other names of its arguments (`Path`, `Content`) have. The card of a command that is asked about
//! has the command under its question, whole, whatever the agent titled the call (`Ask::of`); here it had only the title, so the question was the bare command with a mark after it.

use super::antigravity::{says, signed_in};
use super::*;

/// The ask of the real run, as the agent sent it.
fn real_ask() -> Value {
    json!({"jsonrpc": "2.0", "method": "session/request_permission", "id": "1", "params": {
        "sessionId": "s1",
        "toolCall": {
            "sessionUpdate": "tool_call", "toolCallId": "T1", "name": "run_command", "status": "pending", "kind": "execute", "title": "sleep 25",
            "args": {"CommandLine": "sleep 25", "WaitMsBeforeAsync": 10000, "toolSummary": "Sleep for 25 seconds"},
            "rawInput": {"CommandLine": "sleep 25", "WaitMsBeforeAsync": 10000, "toolSummary": "Sleep for 25 seconds"},
        },
        "options": [{"optionId": "allow", "name": "Allow", "kind": "allow_once"}, {"optionId": "deny", "name": "Deny", "kind": "reject_once"}],
    }})
}

/// What the Thread is told of an ask that this agent made, in the details that stand under its question.
fn details_of(ask: Value) -> Vec<Detail> {
    let mut talk = signed_in();
    says(&mut talk, "run it");
    talk.hears(ask);
    talk.heard().into_iter().rev().find_map(|event| if let chat::Event::Ask { details, .. } = event { Some(details) } else { None }).expect("an ask")
}

#[test]
fn the_command_that_antigravity_asks_about_stands_under_the_question_as_the_other_agents_do() {
    let details = details_of(real_ask());
    assert!(details.contains(&Detail::Output("$ sleep 25".into())), "{details:?}");
}

#[test]
fn a_command_of_several_lines_is_told_line_by_line_and_a_call_with_no_command_has_none() {
    let mut many = real_ask();
    many["params"]["toolCall"]["rawInput"]["CommandLine"] = json!("cd /tmp\nls -la");
    let details = details_of(many);
    let lines: Vec<&str> = details.iter().filter_map(|detail| if let Detail::Output(line) = detail { Some(line.as_str()) } else { None }).collect();
    assert_eq!(lines, ["$ cd /tmp", "ls -la"]);
    let mut none = real_ask();
    none["params"]["toolCall"]["rawInput"] = json!({"toolSummary": "Sleep for 25 seconds"});
    assert!(!details_of(none).iter().any(|detail| matches!(detail, Detail::Output(line) if line.starts_with("$ "))));
}
