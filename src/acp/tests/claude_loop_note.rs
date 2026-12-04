//! A loop that Claude Code's `/loop` makes. The command is a model turn that calls the tool `CronCreate` (kind `other`) and says, in its own message, that the job was made; the job
//! then lives in Claude Code's session and fires a turn of its own every time (the study of 2026-12-05: `/loop 5m echo hi`, the call's result `Scheduled recurring job 65166f3d (Every 5
//! minutes). Next run: ... Session-only (not written to disk, dies when Claude exits)`). Nothing of the Thread said afterwards that a loop was there or that it went with the session, so
//! the Thread now says it in a line when the job is made and one when it is ended. A job that fires once, one that was not made and a delete of a job that was never seen make no line.
//! The shapes are the adapter's as the engine is told them; no agent runs here.

use super::*;

/// A Thread of Claude Code whose first turn began with the command.
fn started() -> Talk {
    let command = "npx -y @agentclientprotocol/claude-agent-acp".split_whitespace().map(str::to_string).collect();
    let mut talk = Talk::new(Options { command, prompt: Some("/loop 5m echo hi".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// The call that makes or ends a job, as the adapter says its first word.
fn call_of(id: &str, tool: &str, input: Value) -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": id, "title": tool, "kind": "other", "status": "in_progress",
        "rawInput": input, "_meta": {"claudeCode": {"toolName": tool}},
    })
}

/// Its end, with the words of its result.
fn ended(id: &str, tool: &str, status: &str, words: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call_update", "toolCallId": id, "status": status,
        "content": [{"type": "content", "content": {"type": "text", "text": words}}],
        "_meta": {"claudeCode": {"toolName": tool}},
    })
}

/// The lines the Thread was told since it last looked.
fn notes(talk: &mut Talk) -> Vec<String> {
    talk.heard()
        .into_iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad: false } => Some(text),
            _ => None,
        })
        .collect()
}

/// What `CronCreate` answered in the real run, as far as the study kept it.
const MADE: &str = "Scheduled recurring job 65166f3d (Every 5 minutes). Next run: Dec 5 5:36pm. Session-only (not written to disk, dies when Claude exits). Auto-expires after 30 days.";

#[test]
fn a_loop_that_is_made_is_told_in_a_line_that_says_when_it_fires_and_that_it_goes_with_the_session_and_its_end_in_another() {
    let mut talk = started();
    talk.update(call_of("c1", "CronCreate", json!({"cron": "*/5 * * * *", "prompt": "echo hi", "recurring": true})));
    assert_eq!(notes(&mut talk), Vec::<String>::new(), "nothing is told before the job is made");
    talk.update(ended("c1", "CronCreate", "completed", MADE));
    assert_eq!(notes(&mut talk), ["a loop runs every 5 minutes, and it stops when this session ends"]);
    talk.update(call_of("c2", "CronDelete", json!({"id": "65166f3d"})));
    talk.update(ended("c2", "CronDelete", "completed", "Cancelled job 65166f3d."));
    assert_eq!(notes(&mut talk), ["the loop was stopped"]);
}

#[test]
fn a_job_that_lasts_past_the_session_does_not_say_that_it_stops_with_it_and_one_with_no_words_says_only_that_it_runs() {
    let mut talk = started();
    talk.update(call_of("c1", "CronCreate", json!({"cron": "0 * * * *", "prompt": "check", "recurring": true, "durable": true})));
    talk.update(ended("c1", "CronCreate", "completed", "Scheduled recurring job 0a1b2c3d (Every hour). Next run: Dec 5 6:00pm. Saved to the project's schedule file."));
    assert_eq!(notes(&mut talk), ["a loop runs every hour"]);
    talk.update(call_of("c2", "CronCreate", json!({"cron": "*/10 * * * *", "prompt": "x"})));
    talk.update(ended("c2", "CronCreate", "completed", ""));
    assert_eq!(notes(&mut talk), ["a loop runs"]);
}

#[test]
fn a_job_that_fires_once_a_call_that_failed_and_a_delete_of_a_job_never_seen_make_no_line() {
    let mut talk = started();
    talk.update(call_of("c1", "CronCreate", json!({"cron": "30 17 5 12 *", "prompt": "once", "recurring": false})));
    talk.update(ended("c1", "CronCreate", "completed", "Scheduled one-shot job 11112222 (Dec 5 5:30pm). Session-only."));
    talk.update(call_of("c2", "CronCreate", json!({"cron": "*/5 * * * *", "prompt": "echo hi", "recurring": true})));
    talk.update(ended("c2", "CronCreate", "failed", "Invalid cron expression"));
    talk.update(call_of("c3", "CronDelete", json!({"id": "deadbeef"})));
    talk.update(ended("c3", "CronDelete", "completed", "Cancelled job deadbeef."));
    assert_eq!(notes(&mut talk), Vec::<String>::new());
}
