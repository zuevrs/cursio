//! What the Thread says of a command that pi ran. pi's `bash` writes `(no output)` where the command printed nothing and, behind an empty line, `Command exited with code N` where it ended with a code
//! (it fails the call then). Neither is what the command printed, so the row has the lines of the command and its code, as the row of every agent's command has, and the words of other tools are
//! left as they came. The words are those of pi's own `bash` (the tool of `packages/coding-agent`), as another product's tests of pi's records have them; no real pi was run.

use super::stand_in::*;
use super::*;
use crate::acp::Detail;
use crate::chat;

/// The id of the session that the stand-in is in.
const SESSION: &str = "11111111-2222-3333-4444-555555555555";

/// A bridge whose run is at work, with nothing left unread.
fn at_work() -> Wire {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    wire.take();
    wire
}

/// The update that ends the call `id`, after pi ran a command with these words and the call went well or failed.
fn ended_with(name: &str, words: &str, failed: bool) -> Value {
    let mut wire = at_work();
    wire.pi_says(tool_start("t1", name, json!({"command": "run it"})));
    wire.pi_says(tool_end("t1", name, words, failed));
    wire.updates().into_iter().find(|update| update["sessionUpdate"] == "tool_call_update").expect("the call ended")
}

/// The words that the update gives the row, none where it gives none.
fn printed_in(update: &Value) -> Option<String> {
    update["content"][0]["content"]["text"].as_str().map(str::to_string)
}

/// How the call ended in the Thread after these records of a run: whether it went well, and the lines and the code that its row has.
fn row_after(records: &[Value]) -> (bool, Vec<Detail>) {
    let mut rig = Rig::new(Some("go"));
    rig.up();
    rig.talk.heard();
    rig.play(records);
    rig.talk
        .heard()
        .iter()
        .find_map(|event| if let chat::Event::ToolEnded { ok, details, .. } = event { Some((*ok, details.clone())) } else { None })
        .expect("the call ended")
}

fn lines(printed: &[&str]) -> Vec<Detail> {
    printed.iter().map(|line| Detail::Output(line.to_string())).collect()
}

#[test]
fn a_command_that_printed_nothing_has_no_lines() {
    let ended = ended_with("bash", "(no output)", false);
    assert_eq!(ended["status"], "completed");
    assert_eq!(printed_in(&ended), None, "pi's line for no output is not what the command printed: {ended}");
    // What pi sent is kept as it came, for what reads it.
    assert_eq!(ended["rawOutput"]["content"][0]["text"], "(no output)");
}

#[test]
fn a_command_that_failed_says_what_it_printed_and_its_code_and_not_the_line_that_pi_writes_for_the_code() {
    let ended = ended_with("bash", "ls: nope: No such file or directory\n\nCommand exited with code 1", true);
    assert_eq!(ended["status"], "failed");
    assert_eq!(printed_in(&ended).as_deref(), Some("ls: nope: No such file or directory"));
    assert_eq!(ended["rawOutput"]["exitCode"], 1, "the code is where the code of every agent's command is: {ended}");
    // Lines that the command printed apart stay, and the last of pi's lines is the one that is read.
    let ended = ended_with("bash", "one\n\ntwo\n\nCommand exited with code 12", true);
    assert_eq!((printed_in(&ended).as_deref(), ended["rawOutput"]["exitCode"].as_i64()), (Some("one\n\ntwo"), Some(12)));
    // A code of Windows that is far above the numbers of other systems is read all the same.
    let ended = ended_with("bash", "boom\n\nCommand exited with code 3221225477", true);
    assert_eq!(ended["rawOutput"]["exitCode"].as_i64(), Some(3_221_225_477));
}

#[test]
fn a_command_that_failed_and_printed_nothing_says_only_its_code() {
    let ended = ended_with("bash", "(no output)\n\nCommand exited with code 2", true);
    assert_eq!(printed_in(&ended), None, "{ended}");
    assert_eq!(ended["rawOutput"]["exitCode"], 2);
    let ended = ended_with("bash", "Command exited with code 7", true);
    assert_eq!((printed_in(&ended), ended["rawOutput"]["exitCode"].as_i64()), (None, Some(7)));
}

#[test]
fn the_other_words_that_pi_writes_stay_as_they_came() {
    // The notice of an output that was cut, with the code behind it: only the code line goes.
    let cut = "line 399\nline 400\n\n[Showing lines 201-400 of 400. Full output: /tmp/pi-bash-4.log]";
    let ended = ended_with("bash", &format!("{cut}\n\nCommand exited with code 1"), true);
    assert_eq!(printed_in(&ended).as_deref(), Some(cut));
    // A command that ran too long or was stopped has no code, and says why in pi's words.
    for words in ["partial\n\nCommand timed out after 5 seconds", "Command aborted"] {
        let ended = ended_with("bash", words, true);
        assert_eq!(printed_in(&ended).as_deref(), Some(words), "{ended}");
        assert!(ended["rawOutput"].get("exitCode").is_none(), "no code was told: {ended}");
    }
}

#[test]
fn words_that_only_look_like_pis_are_what_the_command_or_the_tool_printed() {
    // A command that went well and printed the line itself: pi fails the call that ends with a code, so this one is the command's.
    let own = "all done\n\nCommand exited with code 3";
    let ended = ended_with("bash", own, false);
    assert_eq!((printed_in(&ended).as_deref(), ended["rawOutput"].get("exitCode").is_none()), (Some(own), true));
    // A code that is no number, and a line that is not the last of the words.
    for words in ["x\n\nCommand exited with code soon", "x\n\nCommand exited with code 3\n\nmore", "Command exited with code 3 times\n\nx"] {
        let ended = ended_with("bash", words, true);
        assert_eq!(printed_in(&ended).as_deref(), Some(words), "{ended}");
    }
    // Another tool's words are its own, whatever they are.
    for words in ["(no output)", "a\n\nCommand exited with code 4"] {
        let ended = ended_with("read", words, true);
        assert_eq!(printed_in(&ended).as_deref(), Some(words), "{ended}");
        assert!(ended["rawOutput"].get("exitCode").is_none(), "{ended}");
    }
}

#[test]
fn a_command_that_has_printed_nothing_yet_is_not_a_row_of_lines_while_it_runs() {
    let mut wire = at_work();
    wire.pi_says(tool_start("t1", "bash", json!({"command": "sleep 5"})));
    wire.take();
    let update = |name: &str, words: &str| json!({"type": "tool_execution_update", "toolCallId": "t1", "toolName": name, "args": {}, "partialResult": {"content": [{"type": "text", "text": words}]}});
    wire.pi_says(update("bash", "(no output)"));
    assert!(wire.updates().is_empty(), "a line that the command did not print is no news of the row");
    wire.pi_says(update("bash", "step 1"));
    let told = wire.updates();
    assert_eq!((told.len(), told[0]["content"][0]["content"]["text"].as_str()), (1, Some("step 1")));
    // The same words from another tool are what it says.
    wire.pi_says(update("read", "(no output)"));
    assert_eq!(wire.updates().len(), 1);
}

#[test]
fn the_row_of_a_command_has_its_lines_and_its_code_and_none_of_pis_words() {
    let run = |printed: &str, failed: bool| {
        row_after(&[agent_start(), tool_start("c1", "bash", json!({"command": "run it"})), tool_end("c1", "bash", printed, failed), agent_end("stop", None), agent_settled()])
    };
    assert_eq!(run("(no output)", false), (true, Vec::new()));
    assert_eq!(run("one\ntwo", false), (true, lines(&["one", "two"])));
    assert_eq!(run("ls: nope\n\nCommand exited with code 1", true), (false, [lines(&["ls: nope"]), vec![Detail::Exit(1)]].concat()));
    assert_eq!(run("(no output)\n\nCommand exited with code 2", true), (false, vec![Detail::Exit(2)]));
}

#[test]
fn a_session_that_is_gone_back_to_tells_the_command_as_it_was_told_live() {
    let mut wire = Wire::started_in(SESSION);
    wire.pi.history = vec![
        json!({"role": "user", "content": "run them"}),
        json!({"role": "assistant", "content": [
            {"type": "toolCall", "id": "call-1", "name": "bash", "arguments": {"command": "true"}},
            {"type": "toolCall", "id": "call-2", "name": "bash", "arguments": {"command": "false"}},
        ]}),
        json!({"role": "toolResult", "toolCallId": "call-1", "toolName": "bash", "isError": false, "content": [{"type": "text", "text": "(no output)"}]}),
        json!({"role": "toolResult", "toolCallId": "call-2", "toolName": "bash", "isError": true, "content": [{"type": "text", "text": "(no output)\n\nCommand exited with code 1"}]}),
    ];
    wire.asks(1, "session/load", json!({"sessionId": SESSION, "cwd": "/work", "mcpServers": []}));
    let told = updates(&wire.kept);
    let ended: Vec<&Value> = told.iter().filter(|update| update["sessionUpdate"] == "tool_call_update").collect();
    assert_eq!(ended.len(), 2, "{told:?}");
    assert!(ended.iter().all(|update| update.get("content").is_none()), "neither call printed a line: {ended:?}");
    assert_eq!((ended[0].get("rawOutput").and_then(|raw| raw.get("exitCode")), ended[1]["rawOutput"]["exitCode"].as_i64()), (None, Some(1)));
}
