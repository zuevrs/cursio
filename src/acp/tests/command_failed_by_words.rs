//! A command that its agent called `completed`, and told no code of, whose last lines are a shell's words for a command that did not run, ends in the Thread as a call that failed
//! (`activity::says_it_failed`); a code that the agent told wins over any word, and what is no command is not read.

use super::*;
use crate::acp::Detail;

/// How the Thread is told that a call of `kind` ended, when the agent says `status` of it, printed `output` and gave back `raw`.
fn ended(kind: &str, status: &str, output: &str, raw: Value) -> (bool, Vec<Detail>) {
    let mut talk = thread();
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "c1", "title": "Run it", "kind": kind, "status": status,
        "rawInput": {"command": "foo"}, "rawOutput": raw,
        "content": [{"type": "content", "content": {"type": "text", "text": output}}],
    }));
    talk.heard()
        .into_iter()
        .find_map(|event| if let chat::Event::ToolEnded { ok, details, .. } = event { Some((ok, details)) } else { None })
        .expect("the call ended")
}

#[test]
fn a_command_called_done_whose_last_lines_say_that_it_did_not_run_ends_as_failed() {
    for output in [
        "bash: foo: command not found",
        "zsh: command not found: foo",
        "sh: 1: foo: not found",
        "foo : The term 'foo' is not recognized as the name of a cmdlet, function, script file, or operable program.",
        "starting\n<exited with exit code 2>",
    ] {
        let (ok, details) = ended("execute", "completed", output, json!(null));
        assert!(!ok, "{output}");
        assert!(details.iter().any(|detail| matches!(detail, Detail::Output(_))), "what it printed is kept: {details:?}");
    }
}

#[test]
fn a_code_that_the_agent_told_wins_over_the_words() {
    // Zero is told: the words are a text that the command printed, and it went well.
    for raw in [json!({"exitCode": 0}), json!({"exit_code": 0, "output": "x"}), json!({"metadata": {"exit": 0}})] {
        let (ok, details) = ended("execute", "completed", "bash: foo: command not found", raw.clone());
        assert!(ok, "{raw}");
        assert!(!details.iter().any(|detail| matches!(detail, Detail::Exit(_))), "a zero is not told: {details:?}");
    }
    // A code that is not zero is what it ever was: the row has it, and `went_badly` reads it.
    let (ok, details) = ended("execute", "completed", "all fine", json!({"exitCode": 3}));
    assert!((ok, details.last()) == (true, Some(&Detail::Exit(3))), "{details:?}");
}

#[test]
fn a_command_that_printed_the_words_in_its_text_or_a_call_that_is_no_command_goes_well() {
    for output in [
        "If you see `command not found`, add the folder to your PATH.",
        "command not found.md\nexited with exit code 2.txt",
        "docs/setup.md:12:bash: foo: command not found",
    ] {
        assert!(ended("execute", "completed", output, json!(null)).0, "{output}");
    }
    // A file that holds the words is no command's output.
    assert!(ended("read", "completed", "bash: foo: command not found", json!(null)).0);
    // And what the agent said failed is failed, as it was.
    assert!(!ended("execute", "failed", "all fine", json!(null)).0);
}
