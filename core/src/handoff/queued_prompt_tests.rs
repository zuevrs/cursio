//! What a person types while Claude Code is at work on a turn. Claude Code 2.1.292 takes it in at the next step of the turn and writes it as no `user` line: the line is `type: attachment`, and the
//! attachment is a `queued_command` that has the words in `prompt`, what was typed in `commandMode` (`prompt` for words, `bash` for a command of the shell) and who sent it in `origin.kind` (`human`
//! for the person; what a program queued, a notice that a task has ended among it, has another kind, and a line of an older file has no origin). The hand-off reads the words of the person from
//! such a line as it reads them from a `user` line, and nothing that a program queued. The lines here are made to that shape; no file of a real Claude Code was at hand to copy.

use super::*;
use crate::testkit::scratch::Scratch;

fn origin() -> Origin {
    Origin { product: "Claude Code".into(), session: Some("abc-123".into()), folder: "/work/proj".into(), branch: Some("main".into()) }
}

/// The line that is written for a queued command: `prompt` is what was typed, `mode` what kind of thing it was, and `origin` the kind of the sender (none where the line says none).
fn queued(prompt: serde_json::Value, mode: &str, origin: Option<&str>) -> String {
    let mut attachment = serde_json::json!({"type": "queued_command", "prompt": prompt, "source_uuid": "u-1", "commandMode": mode});
    if let Some(kind) = origin {
        attachment["origin"] = serde_json::json!({"kind": kind});
    }
    serde_json::json!({"type": "attachment", "attachment": attachment, "uuid": "q-1", "sessionId": "abc-123"}).to_string()
}

#[test]
fn a_prompt_typed_while_a_turn_was_at_work_is_what_the_person_asked_and_what_a_program_queued_is_not() {
    let lines = [
        serde_json::json!({"type": "user", "cwd": "/work/proj", "message": {"role": "user", "content": "Fix the build"}}).to_string(),
        serde_json::json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": "On it."}]}}).to_string(),
        queued(serde_json::json!("Also run the tests"), "prompt", Some("human")),
        // A line with no origin: what is queued with none is the person's.
        queued(serde_json::json!("And tell me what failed"), "prompt", None),
        // The words of a prompt that came with a picture are a list of parts, as the content of a `user` line is.
        queued(serde_json::json!([{"type": "text", "text": "Then ship it"}]), "prompt", Some("human")),
        // What a program queued, and what the person typed that is no words for the agent: none of it is something that the person asked.
        queued(serde_json::json!("The build ended with 3 errors"), "prompt", Some("task-notification")),
        queued(serde_json::json!("A note that a program wrote"), "prompt", Some("coordinator")),
        queued(serde_json::json!("A task ended"), "task-notification", None),
        queued(serde_json::json!("ls -la"), "bash", Some("human")),
        // An attachment of another kind, with a `prompt` of its own.
        serde_json::json!({"type": "attachment", "attachment": {"type": "todo_reminder", "prompt": "Do not read me"}}).to_string(),
        serde_json::json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": "Build is green."}]}}).to_string(),
    ];
    let root = Scratch::new("handoff-queued-prompts");
    root.create();
    let file = root.join("s.jsonl");
    std::fs::write(&file, lines.join("\n")).unwrap();
    let brief = read_file(Product::Claude, &file, origin(), &[]).unwrap();
    assert_eq!(brief.asked, ["Fix the build", "Also run the tests", "And tell me what failed", "Then ship it"], "what was typed in the middle of a turn was asked");
    assert_eq!(brief.asks, 4);
    assert_eq!(brief.goal, "Fix the build", "the goal is what was asked first");
    assert_eq!(brief.last, "Build is green.");
}
