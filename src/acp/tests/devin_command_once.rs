//! The permission that a real Devin 3000.14 asks before it runs a command (`captures/devin-2026-12-11-edit`, `captures/devin-2026-12-11-plan-mode-approve`): the request names only the call
//! (`toolCall.toolCallId`), which the agent told before, with the command in `rawInput.command` and the same command again in a block of its content, a preview of a shell command
//! (`cognition.ai/preview_is_shell_command`). The block under the question has the command once; it had it twice, `$ rm /tmp/work/a.txt` and then `rm /tmp/work/a.txt` under it.

use super::helper_card_support::at_work;
use super::*;
use crate::acp::transcript::ask_details_of;
use crate::vendors::VendorId;

/// The content of the call as the agent sent it: the preview of the command, and `words` of its own after it.
fn content(command: &str, words: &[&str]) -> Vec<Value> {
    let preview = json!({"type": "content", "content": {"type": "resource", "resource": {"mimeType": "text/x-shellscript", "text": command, "uri": "tool://preview"},
        "_meta": {"cognition.ai/preview_is_shell_command": true}}});
    std::iter::once(preview).chain(words.iter().map(|text| json!({"type": "content", "content": {"type": "text", "text": text}}))).collect()
}

/// The lines under the question, when the agent asked to run `command` and said `words` of it too.
fn under_the_question(command: &str, words: &[&str]) -> Vec<String> {
    let mut talk = at_work(VendorId::Devin);
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "T3", "title": "Ran rm", "kind": "execute", "content": content(command, words),
        "rawInput": {"command": command}, "_meta": {"cognition.ai/commandNames": ["rm"]},
    }));
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "method": "session/request_permission", "id": "1", "params": {
        "sessionId": "s1", "toolCall": {"toolCallId": "T3"},
        "options": [{"optionId": "allow_once", "name": "Allow", "kind": "allow_once"}, {"optionId": "reject_once", "name": "Reject", "kind": "reject_once"}],
    }}));
    let details = talk.heard().into_iter().rev().find_map(|event| if let chat::Event::Ask { details, .. } = event { Some(details) } else { None }).expect("an ask");
    details.into_iter().filter_map(|detail| if let Detail::Output(line) = detail { Some(line) } else { None }).collect()
}

#[test]
fn the_command_that_devin_gives_twice_stands_under_the_question_once() {
    // Without this the test would pass on a card that never gave the preview: it is read as lines of the call.
    let (read, _) = ask_details_of(&content("rm /tmp/work/a.txt", &[]));
    assert_eq!(read, [Detail::Output("rm /tmp/work/a.txt".into())]);
    assert_eq!(under_the_question("rm /tmp/work/a.txt", &[]), ["$ rm /tmp/work/a.txt"]);
    assert_eq!(under_the_question("cd /tmp\nls -la", &[]), ["$ cd /tmp", "ls -la"], "a command of several lines is told line by line, once");
}

#[test]
fn what_the_agent_says_of_the_command_besides_the_command_stays_under_it() {
    assert_eq!(under_the_question("rm /tmp/work/a.txt", &["Removes the scratch file."]), ["$ rm /tmp/work/a.txt", "Removes the scratch file."]);
}

/// Steps are counted and not the time (`LOOKED_AT`, which `left_unsaid` bumps for every line of the command it reads and every line of the preview it compares): a command of a thousand lines, more
/// than five thousand characters, costs a look or two for each line, far under the million that a look at each pair of lines is. The lines past the few that are told (`MOST_COMMAND_LINES`) are in the
/// set all the same, so a line of the preview is found as the command's however far down it is.
#[test]
fn a_command_of_a_thousand_lines_is_told_once_with_a_look_for_each_line_and_not_for_each_pair() {
    let command: String = (0..1_000).map(|n| format!("e {n}\n")).collect();
    assert!(command.len() > 5_000, "a long command");
    crate::acp::ask::LOOKED_AT.with(|looks| looks.set(0));
    let under = under_the_question(&command, &[]);
    let looks = crate::acp::ask::LOOKED_AT.with(std::cell::Cell::get);
    assert!(looks > 0, "the lines were looked at on the thread of the test");
    assert!(looks <= 20 * 1_000, "{looks} looks for a command of a thousand lines: a look for each pair of lines would be a million");
    assert_eq!(under.first().map(String::as_str), Some("$ e 0"));
    assert_eq!(under.iter().filter(|line| *line == "e 1").count(), 1, "a line of the command stands once: {under:?}");
    assert!(!under.iter().any(|line| line == "e 999"), "the end of the preview is the command again, and is left out as its beginning is: {under:?}");
}
