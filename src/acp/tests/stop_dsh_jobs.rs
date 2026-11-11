//! A Stop that met a job that dsh's model had run in the background (`stop_left_jobs` of dsh's card, `fix336_dsh_stop_background_jobs`). On the real wire
//! of 2026-11-11, six times: `bash` with `run_in_background` is over as it starts the job (`started background job bash-1`), the model waits for it with
//! `job_output` (`wait`), the Stop ends that call (`Error: wait aborted`) and not the job, which ran on to its end while the Thread said `cancelled`. The card
//! reads the calls of the turn now: a job that no call shows over is a job that the Stop left, the line of the Stop says that it may still be running (as it
//! does for an open command), and the shells of the turn are ended a moment later (`stop_ends_commands`, as Codex's are). Every shape here is one that dsh
//! told, with its kind `other` and the name of the tool for its title: no real agent is run.

use super::stop_may_run::{at_work, ended_with, is_stopped_with, stopped};
use super::*;
use crate::vendors::{StoppedCall, VendorId};

const MAY_RUN: &str = "Stopped, may still be running";

/// A call's end as dsh tells it: `completed`, with its words in one block of `content`.
fn ended(call_id: &str, words: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": call_id, "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": words}}]})
}

/// A call that failed, as dsh tells it: `failed`, with `Error: ...` in its `content`.
fn failed(call_id: &str, words: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": call_id, "status": "failed",
        "content": [{"type": "content", "content": {"type": "text", "text": words}}]})
}

/// A call of dsh, begun and not ended: its kind is `other`, its title the name of its tool, and `input` what it was given.
fn begun(call_id: &str, tool: &str, input: Value) -> Value {
    let mut call = call(call_id, tool, "other", "in_progress");
    call["rawInput"] = input;
    call
}

/// `bash` run in the background: told as begun, and over at once with the id of the job.
fn job_started(call_id: &str, command: &str, job: &str) -> Vec<Value> {
    vec![
        begun(call_id, "bash", json!({"command": command, "description": "Run it in the background", "run_in_background": true})),
        ended(call_id, &format!("started background job {job}")),
    ]
}

/// `job_output` that waits for the end of `job` and has not come back.
fn waiting_for(call_id: &str, job: &str) -> Value {
    begun(call_id, "job_output", json!({"job_id": job, "wait": true}))
}

/// A Thread of dsh in its first turn that has been told `updates` in order, and the person presses Stop: what the window was told.
fn stopped_after(updates: &[Value]) -> Vec<chat::Event> {
    let mut talk = at_work(VendorId::Dsh, None);
    for update in updates {
        talk.update(update.clone());
    }
    talk.heard();
    stopped(&mut talk, 3)
}

/// The words of the line that ends the turn that `stopped_after` stopped.
fn the_stop_says(updates: &[Value]) -> String {
    match ended_with(&stopped_after(updates)) {
        Some((chat::How::Stopped, words)) => words,
        other => format!("not a Stop: {other:?}"),
    }
}

#[test]
fn a_stop_while_dsh_waits_for_a_job_it_ran_in_the_background_says_that_it_may_still_be_running() {
    // The wire as it was seen: the start of the job is over, `job_output` waits for the job and is open as Stop is pressed, and the agent ends that call
    // (`Error: wait aborted`) before it ends the turn.
    let mut talk = at_work(VendorId::Dsh, None);
    for update in job_started("b1", "sleep 30; echo finished-ok", "bash-1") {
        talk.update(update);
    }
    talk.update(waiting_for("w1", "bash-1"));
    talk.heard();
    talk.says(chat::Input::Cancel);
    talk.update(failed("w1", "Error: wait aborted"));
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    assert!(is_stopped_with(&told, MAY_RUN), "{:?}", ended_with(&told));
    // The Stop was sent as it always was, once, and nothing else was asked of the agent: the job is ended later, by the program of the pane.
    let asked: Vec<String> = talk.sent_methods().into_iter().filter(|method| method != "initialize" && method != "session/new").collect();
    assert_eq!(asked, ["session/prompt", "session/cancel"], "the Stop is the one thing sent");
    let screen = talk.plain();
    assert!(screen.contains(MAY_RUN), "the plain screen says it too: {screen}");
}

#[test]
fn a_job_that_is_started_and_not_shown_over_is_enough_whatever_the_agent_does_at_the_stop() {
    // The model is thinking when Stop is pressed: no call is open, and the job that it began goes on all the same.
    assert_eq!(the_stop_says(&job_started("b1", "sleep 30", "bash-1")), MAY_RUN);
    // The job's own call was told as begun and not yet as ended: that is an open command, as it was before.
    let began = begun("b1", "bash", json!({"command": "sleep 30", "run_in_background": true}));
    assert_eq!(the_stop_says(&[began]), MAY_RUN);
}

#[test]
fn a_job_that_job_output_met_the_end_of_is_over_and_the_stop_says_cancelled() {
    let mut updates = job_started("b1", "sleep 4; echo finished-ok", "bash-1");
    updates.push(waiting_for("w1", "bash-1"));
    updates.push(ended("w1", "finished-ok\n[status: completed, exit code: 0]"));
    assert_eq!(the_stop_says(&updates), "cancelled");
    // Whatever the job came to: a status that is not `running` is its end.
    for status in ["[status: failed, exit code: 1]", "[status: killed]", "[status: timed out]"] {
        let mut over = job_started("b1", "sleep 4", "bash-1");
        over.push(begun("w1", "job_output", json!({"job_id": "bash-1"})));
        over.push(ended("w1", &format!("some output\n{status}")));
        assert_eq!(the_stop_says(&over), "cancelled", "{status}");
    }
    // A look that found the job at work (`job_output` that does not wait) says nothing of its end.
    let mut at_work_still = job_started("b1", "sleep 30", "bash-1");
    at_work_still.push(begun("w1", "job_output", json!({"job_id": "bash-1"})));
    at_work_still.push(ended("w1", "line 1\n[status: running]"));
    assert_eq!(the_stop_says(&at_work_still), MAY_RUN);
}

#[test]
fn a_job_that_job_kill_ended_is_over_and_one_that_it_did_not_is_not() {
    let mut updates = job_started("b1", "sleep 120", "bash-2");
    updates.push(begun("k1", "job_kill", json!({"job_id": "bash-2", "reason": "not needed"})));
    // The kill is asked and has not come back: nothing is known of the job.
    assert_eq!(the_stop_says(&updates), MAY_RUN);
    // It came back, as it did on the wire.
    updates.push(ended("k1", "requested cancellation of job bash-2"));
    assert_eq!(the_stop_says(&updates), "cancelled");
    // A kill that failed says nothing of the job either.
    let mut refused = job_started("b1", "sleep 120", "bash-2");
    refused.push(begun("k1", "job_kill", json!({"job_id": "bash-2"})));
    refused.push(failed("k1", "Error: no such job"));
    assert_eq!(the_stop_says(&refused), MAY_RUN);
    // And a kill of another job is not the end of this one.
    let mut other = job_started("b1", "sleep 120", "bash-2");
    other.push(begun("k1", "job_kill", json!({"job_id": "bash-1"})));
    other.push(ended("k1", "requested cancellation of job bash-1"));
    assert_eq!(the_stop_says(&other), MAY_RUN);
}

#[test]
fn a_job_list_that_says_killed_or_completed_ends_those_jobs_and_one_that_says_running_does_not() {
    let list = |words: &str| vec![begun("l1", "job_list", json!({})), ended("l1", words)];
    let mut both = job_started("b1", "sleep 4; echo finished-ok", "bash-1");
    both.extend(job_started("b2", "sleep 120", "bash-2"));
    // The wire as it was seen: one line for each job, with the command after a dash.
    let mut over = both.clone();
    over.extend(list("bash-1 [bash] completed \u{2014} sleep 4; echo finished-ok\nbash-2 [bash] killed \u{2014} sleep 120"));
    assert_eq!(the_stop_says(&over), "cancelled");
    // One of them goes on.
    let mut one = both.clone();
    one.extend(list("bash-1 [bash] completed \u{2014} sleep 4; echo finished-ok\nbash-2 [bash] running \u{2014} sleep 120"));
    assert_eq!(the_stop_says(&one), MAY_RUN);
    // And a list that has not come back says nothing.
    let mut asked = both;
    asked.push(begun("l1", "job_list", json!({})));
    assert_eq!(the_stop_says(&asked), MAY_RUN);
}

#[test]
fn of_two_jobs_one_over_the_stop_says_that_one_may_still_be_running_whichever_began_first() {
    for (over, running) in [("bash-1", "bash-2"), ("bash-2", "bash-1")] {
        let mut updates = job_started("b1", "sleep 4", over);
        updates.extend(job_started("b2", "sleep 120", running));
        updates.push(begun("w1", "job_output", json!({"job_id": over, "wait": true})));
        updates.push(ended("w1", "finished-ok\n[status: completed, exit code: 0]"));
        assert_eq!(the_stop_says(&updates), MAY_RUN, "{over} is over and {running} goes on");
        // When the other is ended too, nothing is left.
        updates.push(begun("k1", "job_kill", json!({"job_id": running, "reason": "not needed"})));
        updates.push(ended("k1", &format!("requested cancellation of job {running}")));
        assert_eq!(the_stop_says(&updates), "cancelled", "{over} and {running} are both over");
    }
}

#[test]
fn a_foreground_command_that_ended_is_no_job_and_the_stop_says_cancelled() {
    let ran = [begun("c1", "bash", json!({"command": "echo hi"})), ended("c1", "hi")];
    assert_eq!(the_stop_says(&ran), "cancelled");
    // A command that only prints the words of a job's start is no job: it was not given `run_in_background`.
    let printed = [
        begun("c2", "bash", json!({"command": "echo started background job bash-1"})),
        ended("c2", "started background job bash-1"),
    ];
    assert_eq!(the_stop_says(&printed), "cancelled");
    // A command that was begun in the background and did not start has no job to leave.
    let refused = [
        begun("c3", "bash", json!({"command": "sleep 30", "run_in_background": true})),
        failed("c3", "Error: could not start the job"),
    ];
    assert_eq!(the_stop_says(&refused), "cancelled");
}

#[test]
fn only_dsh_says_that_a_stop_left_a_job_that_no_open_call_stands_for() {
    let input = json!({"command": "sleep 30", "run_in_background": true});
    let calls = [StoppedCall { title: "sleep 30", input: Some(&input), results: vec!["started background job bash-1"] }];
    let saying: Vec<&str> = crate::vendors::all().iter().filter(|id| id.spec().acp_quirks.stop_left_jobs(&calls)).map(|id| id.spec().key).collect();
    assert_eq!(saying, ["dsh"], "the one agent whose Stop was seen to leave a job (the real wire of 2026-11-11); no other card changes");
    // Nothing is asked of a card with no calls.
    assert!(crate::vendors::all().iter().all(|id| !id.spec().acp_quirks.stop_left_jobs(&[])));
}

// ---- the words that the card reads, one by one

/// One call as the engine hands it to the card.
struct Seen {
    title: &'static str,
    input: Value,
    results: Vec<String>,
}

fn seen(title: &'static str, input: Value, results: &[&str]) -> Seen {
    Seen { title, input, results: results.iter().map(|words| words.to_string()).collect() }
}

/// What dsh's card says of a turn whose calls were these.
fn left_a_job(calls: &[Seen]) -> bool {
    let calls: Vec<StoppedCall<'_>> =
        calls.iter().map(|call| StoppedCall { title: call.title, input: Some(&call.input), results: call.results.iter().map(String::as_str).collect() }).collect();
    VendorId::Dsh.spec().acp_quirks.stop_left_jobs(&calls)
}

fn the_first_job() -> Seen {
    seen("sleep 30", json!({"command": "sleep 30", "run_in_background": true}), &["started background job bash-1"])
}

#[test]
fn a_job_is_a_call_that_was_given_the_flag_and_says_in_its_first_words_that_the_job_started() {
    let job = |input: Value, words: &str| left_a_job(&[seen("sleep 30", input, &[words])]);
    let flagged = || json!({"command": "sleep 30", "run_in_background": true});
    assert!(job(flagged(), "started background job bash-1"));
    assert!(job(flagged(), "  started background job bash-1\nlog: /tmp/bash-1.log"), "words after the id, and room before the words");
    // No flag, a flag that is not `true`, or a command that only prints the words.
    assert!(!job(json!({"command": "echo started background job bash-1"}), "started background job bash-1"));
    assert!(!job(json!({"run_in_background": false}), "started background job bash-1"));
    assert!(!job(json!({"run_in_background": "true"}), "started background job bash-1"));
    assert!(!left_a_job(&[Seen { title: "sleep 30", input: Value::Null, results: vec!["started background job bash-1".into()] }]));
    // The words begin the result: one that holds them further on, or that says an error, is no job.
    assert!(!job(flagged(), "Error: could not start"));
    assert!(!job(flagged(), "$ echo started background job bash-1"));
    assert!(!job(flagged(), "started background job "), "a start with no id has no job to follow");
    // The id ends where its word does, so a full stop after it is not part of it and the call that ends the job is found.
    assert!(!left_a_job(&[
        seen("sleep 30", flagged(), &["started background job bash-1."]),
        seen("job_output", json!({"job_id": "bash-1"}), &["[status: completed, exit code: 0]"]),
    ]));
}

#[test]
fn the_status_of_a_job_is_the_last_mark_of_what_job_output_gave_back_and_anything_but_running_ends_it() {
    let stands = |words: &str| left_a_job(&[the_first_job(), seen("job_output", json!({"job_id": "bash-1"}), &[words])]);
    assert!(!stands("finished-ok\n[status: completed, exit code: 0]"));
    assert!(!stands("[status: failed, exit code: 1]"));
    assert!(!stands("[status: killed]"));
    assert!(stands("partial\n[status: running]"));
    assert!(stands("partial\n[status: running, 3 s]"));
    // The job's own output may print such a mark: the last one, which is the call's own, counts.
    assert!(stands("[status: completed, exit code: 0] is what the script prints\n[status: running]"));
    assert!(!stands("[status: running] is what the script prints\n[status: completed, exit code: 0]"));
    // A result with no mark (the wait was ended, the call failed) says nothing of the job; neither does a mark with no word.
    assert!(stands("Error: wait aborted"));
    assert!(stands(""));
    assert!(stands("[status: ]"));
    // A look at another job is not a look at this one, and neither is a call that was given no job.
    assert!(left_a_job(&[the_first_job(), seen("job_output", json!({"job_id": "bash-2"}), &["[status: completed, exit code: 0]"])]));
    assert!(left_a_job(&[the_first_job(), seen("job_output", json!({}), &["[status: completed, exit code: 0]"])]));
}

#[test]
fn a_list_names_a_job_by_the_whole_of_its_id_and_says_its_status_after_the_kind() {
    let stands = |words: &str| left_a_job(&[the_first_job(), seen("job_list", json!({}), &[words])]);
    assert!(!stands("bash-1 [bash] completed \u{2014} sleep 30"));
    assert!(!stands("bash-10 [bash] running \u{2014} sleep 1\nbash-1 [bash] killed \u{2014} sleep 30"), "the line of the job is found among others");
    // `bash-10` is not `bash-1`, and a line with no status says nothing.
    assert!(stands("bash-10 [bash] completed \u{2014} sleep 30"));
    assert!(stands("bash-1"));
    assert!(stands("bash-1 [bash]"));
    assert!(stands("bash-1 [bash] running \u{2014} sleep 30"));
    assert!(stands("bash-2 [bash] killed \u{2014} sleep 120\nthe job bash-1 completed"), "a line that does not begin with the id is not its line");
    // The tool is told by its title, and a list that is not `job_list` is not one.
    assert!(left_a_job(&[the_first_job(), seen("rg", json!({}), &["bash-1 [bash] completed \u{2014} sleep 30"])]));
}

#[test]
fn a_kill_ends_the_job_only_when_it_came_back_and_said_no_error() {
    let kill = |results: &[&str]| left_a_job(&[the_first_job(), seen("job_kill", json!({"job_id": "bash-1", "reason": "r"}), results)]);
    assert!(!kill(&["requested cancellation of job bash-1"]));
    assert!(kill(&[]), "not come back");
    assert!(kill(&["Error: no such job"]), "dsh words an error as `Error: ...`");
}

// ---- the commands of the turn are ended a moment after the Stop (`stop_ends_commands`)

/// The clock goes on by `by`, and the engine is ticked.
fn after(talk: &mut Talk, by: Duration) {
    talk.later(by);
    talk.ev(Ev::Tick);
}

/// The plain notes among what the window was told.
fn notes_of(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad: false } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_shells_of_a_dsh_turn_are_looked_at_as_it_begins_and_ended_once_one_and_a_half_seconds_after_a_stop_that_left_a_job() {
    let mut talk = at_work(VendorId::Dsh, None);
    assert_eq!(talk.tree_acts, ["look"], "the first turn asks for what runs under the agent");
    for update in job_started("b1", "sleep 30; echo finished-ok", "bash-1") {
        talk.update(update);
    }
    talk.update(waiting_for("w1", "bash-1"));
    talk.heard();
    assert!(is_stopped_with(&stopped(&mut talk, 3), MAY_RUN));
    assert_eq!(talk.tree_acts, ["look"], "the Stop itself ends nothing");
    after(&mut talk, Duration::from_millis(1000));
    assert_eq!(talk.tree_acts, ["look"], "the agent is given its time");
    after(&mut talk, Duration::from_millis(600));
    assert_eq!(talk.tree_acts, ["look", "end"], "the wait is over");
    // The program found the shell of the job and its `sleep`: the Thread says that the command was ended, once, under the line that says that it may be running.
    talk.ev(Ev::CommandsEnded { found: 2 });
    assert_eq!(notes_of(&talk.heard()), [chat::COMMAND_ENDED.to_string()]);
    after(&mut talk, Duration::from_secs(5));
    assert_eq!(talk.tree_acts, ["look", "end"], "told once for a Stop");
    assert!(notes_of(&talk.heard()).is_empty());
}

#[test]
fn an_end_that_found_nothing_of_a_dsh_turn_says_nothing_for_its_card_has_no_note_of_its_own() {
    let mut talk = at_work(VendorId::Dsh, None);
    for update in job_started("b1", "sleep 30", "bash-1") {
        talk.update(update);
    }
    talk.heard();
    assert!(is_stopped_with(&stopped(&mut talk, 3), MAY_RUN));
    after(&mut talk, Duration::from_millis(1600));
    talk.ev(Ev::CommandsEnded { found: 0 });
    assert!(notes_of(&talk.heard()).is_empty(), "the line of the Stop already says that the command may still be running");
}
