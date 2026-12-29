//! A Claude Thread whose agent asked to be woken later is not let go of while the wakeup is to come. Claude Code's `/loop` and its session crons are made by tools that the agent
//! calls (`ScheduleWakeup`, `CronCreate`, `CronDelete`), they live in the program that was asked, and a program that is let go of takes them with it: the turn that they were to begin
//! never comes. The frames are the shapes that the adapter sends for a tool it has no card for (`kind: other`, the name of the tool in `_meta.claudeCode.toolName`, the input in
//! `rawInput` a little after the call begins, the result in the words of its end), with the names that Claude Code gives these tools. No agent runs.

use super::*;

/// A Claude Code Thread: its card says that it comes back from its session.
fn claude() -> Options {
    Options { command: vec!["/opt/fake/claude".into(), "--acp".into()], ..chatty() }
}

/// A Thread with one turn behind it and nothing at work.
fn quiet_thread() -> Talk {
    let mut talk = Talk::new(claude());
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    begin(&mut talk, "hi");
    end(&mut talk);
    talk.heard();
    talk
}

fn begin(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
}

fn end(talk: &mut Talk) {
    let id = talk.sent.iter().rev().find(|value| value["method"] == "session/prompt").and_then(|value| value["id"].as_u64()).expect("a prompt was sent");
    talk.update(said("done"));
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
}

fn asks_to_sleep(talk: &mut Talk) -> bool {
    let before = talk.sleeps;
    talk.says(chat::Input::Sleep);
    talk.sleeps > before
}

fn secs(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

/// The call that a tool is, as the adapter begins it: the input is not said yet.
fn begins(id: &str, tool: &str) -> Value {
    json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": tool, "kind": "other", "status": "pending", "rawInput": {}, "_meta": {"claudeCode": {"toolName": tool}}})
}

/// What the adapter says of it a little after: the whole of the input.
fn is_given(id: &str, tool: &str, input: Value) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "title": tool, "kind": "other", "rawInput": input, "_meta": {"claudeCode": {"toolName": tool}}})
}

/// Its end, with the words of its result.
fn ends(id: &str, tool: &str, status: &str, result: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call_update", "toolCallId": id, "status": status,
        "content": [{"type": "content", "content": {"type": "text", "text": result}}], "_meta": {"claudeCode": {"toolName": tool}},
    })
}

/// A whole call of a tool: begun, given its input, and ended as `status` says.
fn calls_with(talk: &mut Talk, status: &str, id: &str, tool: &str, input: Value, result: &str) {
    talk.update(begins(id, tool));
    talk.update(is_given(id, tool, input));
    talk.update(ends(id, tool, status, result));
}

/// A call that ended well.
fn calls(talk: &mut Talk, id: &str, tool: &str, input: Value, result: &str) {
    calls_with(talk, "completed", id, tool, input, result);
}

/// A `/loop` of a fixed time: the agent makes a cron that repeats, and the tool says the id of the job in its result.
fn makes_a_cron(talk: &mut Talk, call: &str, job: &str) {
    let result = format!("Scheduled recurring job {job} (every 5 minutes). Session-only: it ends when Claude exits. Use CronDelete to cancel it sooner.");
    calls(talk, call, "CronCreate", json!({"cron": "*/5 * * * *", "prompt": "look at the queue", "recurring": true}), &result);
}

fn deletes_a_cron(talk: &mut Talk, call: &str, job: &str) {
    calls(talk, call, "CronDelete", json!({"id": job}), &format!("Cancelled job {job}."));
}

#[test]
fn a_thread_that_asked_for_a_wakeup_is_kept_until_it_is_due_and_has_had_its_grace() {
    let mut talk = quiet_thread();
    begin(&mut talk, "keep an eye on the build");
    let input = json!({"delaySeconds": 1200, "prompt": "look at the build", "reason": "it takes twenty minutes"});
    calls(&mut talk, "toolu_w1", "ScheduleWakeup", input, "Scheduled a wakeup in 20 minutes.");
    end(&mut talk);
    talk.heard();
    assert!(!asks_to_sleep(&mut talk), "the wakeup lives in the program: letting the agent go would lose it");
    talk.later(secs(600));
    assert!(!asks_to_sleep(&mut talk), "half way to it");
    talk.later(secs(600));
    assert!(!asks_to_sleep(&mut talk), "it is due, and the turn that it begins has a moment to say that it began");
    talk.later(secs(300));
    assert!(asks_to_sleep(&mut talk), "the time came and went and nothing began: there is nothing to wait for");
}

#[test]
fn a_cron_that_repeats_keeps_the_agent_until_the_agent_deletes_it_however_long_the_thread_is_quiet() {
    let mut talk = quiet_thread();
    begin(&mut talk, "look at the queue every five minutes");
    makes_a_cron(&mut talk, "toolu_c1", "7f3a9c21");
    end(&mut talk);
    talk.heard();
    assert!(!asks_to_sleep(&mut talk), "the job lives in the program");
    talk.later(secs(2 * 24 * 3600));
    assert!(!asks_to_sleep(&mut talk), "two days with no word in the Thread: the job still fires");
    begin(&mut talk, "stop looking");
    deletes_a_cron(&mut talk, "toolu_c2", "7f3a9c21");
    end(&mut talk);
    talk.heard();
    assert!(asks_to_sleep(&mut talk), "the job is gone: nothing waits");
}

#[test]
fn a_cron_ends_by_its_own_id_and_the_one_that_is_left_keeps_the_agent() {
    let mut talk = quiet_thread();
    begin(&mut talk, "two jobs");
    makes_a_cron(&mut talk, "toolu_c1", "aa11bb22");
    makes_a_cron(&mut talk, "toolu_c2", "cc33dd44");
    deletes_a_cron(&mut talk, "toolu_c3", "aa11bb22");
    end(&mut talk);
    talk.heard();
    assert!(!asks_to_sleep(&mut talk), "one of the two is there");
    begin(&mut talk, "and the other");
    deletes_a_cron(&mut talk, "toolu_c4", "cc33dd44");
    end(&mut talk);
    talk.heard();
    assert!(asks_to_sleep(&mut talk));
}

#[test]
fn a_delete_of_a_job_that_the_adapter_did_not_say_the_id_of_ends_the_oldest_and_one_of_an_id_that_is_not_theirs_ends_none() {
    let mut talk = quiet_thread();
    begin(&mut talk, "a job whose result was not told");
    calls(&mut talk, "toolu_c1", "CronCreate", json!({"cron": "0 * * * *", "prompt": "look"}), "");
    deletes_a_cron(&mut talk, "toolu_c2", "0badc0de");
    end(&mut talk);
    talk.heard();
    assert!(asks_to_sleep(&mut talk), "the one job whose id was never said is the one that is gone");
    // And a job whose id is said is not ended by a delete of another.
    let mut talk = quiet_thread();
    begin(&mut talk, "a job with an id");
    makes_a_cron(&mut talk, "toolu_c1", "aa11bb22");
    deletes_a_cron(&mut talk, "toolu_c2", "ffeeddcc");
    end(&mut talk);
    talk.heard();
    assert!(!asks_to_sleep(&mut talk), "the agent deleted a job that this program did not see made: the one that it did see stands");
}

#[test]
fn a_cron_is_not_waited_for_beyond_what_claude_code_keeps_it_and_one_that_fires_once_is_waited_for_a_day() {
    let mut talk = quiet_thread();
    begin(&mut talk, "a reminder, and a job");
    calls(&mut talk, "toolu_c1", "CronCreate", json!({"cron": "30 15 21 11 *", "prompt": "push the branch", "recurring": false}), "Scheduled one-shot job 5e5e5e5e.");
    end(&mut talk);
    talk.heard();
    talk.later(secs(23 * 3600));
    assert!(!asks_to_sleep(&mut talk), "a reminder for later today");
    talk.later(secs(2 * 3600));
    assert!(asks_to_sleep(&mut talk), "a day and an hour: a time of day that the engine does not read is not waited for for ever");
    let mut talk = quiet_thread();
    begin(&mut talk, "a loop");
    makes_a_cron(&mut talk, "toolu_c2", "9a9a9a9a");
    end(&mut talk);
    talk.heard();
    talk.later(secs(6 * 24 * 3600));
    assert!(!asks_to_sleep(&mut talk), "six days into a week");
    talk.later(secs(2 * 24 * 3600));
    assert!(asks_to_sleep(&mut talk), "Claude Code lets a job that repeats go after a week: nothing is left to wait for");
}

#[test]
fn a_turn_between_two_wakeups_that_asks_for_the_next_keeps_the_agent_to_the_later_time() {
    let mut talk = quiet_thread();
    begin(&mut talk, "loop on the build");
    calls(&mut talk, "toolu_w1", "ScheduleWakeup", json!({"delaySeconds": 1200, "prompt": "look at the build"}), "Scheduled a wakeup in 20 minutes.");
    end(&mut talk);
    talk.heard();
    // The wakeup came: its turn is one like any other, and at its end the agent asks for the next one.
    talk.later(secs(1250));
    begin(&mut talk, "look at the build");
    calls(&mut talk, "toolu_w2", "ScheduleWakeup", json!({"delaySeconds": 1200, "prompt": "look at the build"}), "Scheduled a wakeup in 20 minutes.");
    end(&mut talk);
    talk.heard();
    talk.later(secs(900));
    assert!(!asks_to_sleep(&mut talk), "the next wakeup is not due yet: the first one's time is long past, and it is the second that is waited for");
    talk.later(secs(330));
    assert!(!asks_to_sleep(&mut talk), "the next wakeup is due and has its grace");
    // The agent asked for no more at that turn: the loop is over.
    talk.later(secs(200));
    assert!(asks_to_sleep(&mut talk), "no wakeup is asked for any more");
}

#[test]
fn a_call_that_failed_or_only_looks_at_the_schedule_or_is_another_tool_keeps_nothing() {
    let mut talk = quiet_thread();
    begin(&mut talk, "things that make no job");
    calls_with(&mut talk, "failed", "toolu_f1", "CronCreate", json!({"cron": "not a cron", "prompt": "look"}), "Invalid cron expression");
    calls_with(&mut talk, "failed", "toolu_f2", "ScheduleWakeup", json!({"delaySeconds": 600, "prompt": "look"}), "Not allowed here");
    calls(&mut talk, "toolu_l1", "CronList", json!({}), "No scheduled jobs.");
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "toolu_b1", "title": "grep -r ScheduleWakeup src", "kind": "execute", "status": "pending",
        "rawInput": {"command": "grep -r ScheduleWakeup src"}, "_meta": {"claudeCode": {"toolName": "Bash"}},
    }));
    talk.update(ends("toolu_b1", "Bash", "completed", "nothing"));
    end(&mut talk);
    talk.heard();
    assert!(asks_to_sleep(&mut talk), "nothing was scheduled");
}

#[test]
fn a_delay_that_is_no_number_or_below_nothing_or_beyond_a_day_is_waited_for_by_the_most_the_tool_allows_or_by_a_day() {
    for (delay, waited_for) in [(json!("soon"), 3600), (json!(-5), 3600), (json!(null), 3600), (json!(1e300), 24 * 3600)] {
        let mut talk = quiet_thread();
        begin(&mut talk, "odd words");
        calls(&mut talk, "toolu_w1", "ScheduleWakeup", json!({"delaySeconds": delay, "prompt": "look"}), "Scheduled.");
        end(&mut talk);
        talk.heard();
        talk.later(secs(waited_for - 200));
        assert!(!asks_to_sleep(&mut talk), "{delay}: still within what is waited for");
        talk.later(secs(500));
        assert!(asks_to_sleep(&mut talk), "{delay}: past it, and its grace");
    }
}

#[test]
fn an_input_that_is_no_object_and_a_name_in_another_spelling_make_a_job_like_any_other() {
    let mut talk = quiet_thread();
    begin(&mut talk, "odd calls");
    calls(&mut talk, "toolu_o1", "CronCreate", json!("every five minutes"), "Scheduled recurring job 11111111.");
    end(&mut talk);
    talk.heard();
    assert!(!asks_to_sleep(&mut talk), "a job that repeats, of an input that said nothing that could be read");
    begin(&mut talk, "and another");
    deletes_a_cron(&mut talk, "toolu_o2", "11111111");
    calls(&mut talk, "toolu_o3", "cron_create", json!({"cron": "* * * * *", "prompt": "look"}), "Scheduled recurring job 22222222.");
    end(&mut talk);
    talk.heard();
    assert!(!asks_to_sleep(&mut talk), "the name is read by its letters, as Claude Code or an adapter spells it");
    begin(&mut talk, "end it");
    calls(&mut talk, "toolu_o4", "Cron Delete", json!({"id": "22222222"}), "Cancelled.");
    end(&mut talk);
    talk.heard();
    assert!(asks_to_sleep(&mut talk));
}

#[test]
fn a_wakeup_in_the_history_of_a_session_that_is_gone_back_to_is_not_one_that_is_to_come() {
    let mut talk = Talk::new(Options { resume: Some("s1".into()), ..claude() });
    up_with(&mut talk, json!({"loadSession": true}));
    in_session(&mut talk, "s1", begins("toolu_old", "ScheduleWakeup"));
    in_session(&mut talk, "s1", is_given("toolu_old", "ScheduleWakeup", json!({"delaySeconds": 3600, "prompt": "look"})));
    in_session(&mut talk, "s1", ends("toolu_old", "ScheduleWakeup", "completed", "Scheduled."));
    in_session(&mut talk, "s1", begins("toolu_oldc", "CronCreate"));
    in_session(&mut talk, "s1", is_given("toolu_oldc", "CronCreate", json!({"cron": "*/5 * * * *", "prompt": "look"})));
    in_session(&mut talk, "s1", ends("toolu_oldc", "CronCreate", "completed", "Scheduled recurring job 3c3c3c3c."));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    talk.heard();
    assert!(asks_to_sleep(&mut talk), "what the program of an earlier day was to do is not asked of this one: its jobs ended with it");
}

/// What the window was told, in order, of whether the Thread is idle until its next run.
fn next_run_told(told: &[chat::Event]) -> Vec<bool> {
    told.iter().filter_map(|event| if let chat::Event::NextRun { on } = event { Some(*on) } else { None }).collect()
}

#[test]
fn a_thread_that_waits_for_a_wakeup_is_told_to_the_window_as_idle_until_its_next_run_from_the_end_of_its_turn_to_the_time() {
    let mut talk = quiet_thread();
    begin(&mut talk, "keep an eye on the build");
    let input = json!({"delaySeconds": 1200, "prompt": "look at the build", "reason": "it takes twenty minutes"});
    calls(&mut talk, "toolu_w1", "ScheduleWakeup", input, "Scheduled a wakeup in 20 minutes.");
    assert_eq!(next_run_told(&talk.heard()), Vec::<bool>::new(), "a turn is at work: nothing is idle yet");
    end(&mut talk);
    assert_eq!(next_run_told(&talk.heard()), [true], "the turn is over and the wakeup is to come");
    talk.later(secs(1000));
    talk.ev(Ev::Tick);
    assert_eq!(next_run_told(&talk.heard()), Vec::<bool>::new(), "said once, and not at each beat");
    talk.later(secs(205));
    talk.ev(Ev::Tick);
    assert_eq!(next_run_told(&talk.heard()), [false], "its time came: the turn begins, or it never will, and either way the Thread is not idle until it");
    assert!(!asks_to_sleep(&mut talk), "the agent is still kept for the moment that the turn has to say it began: that is no idling until the next run");
}

#[test]
fn a_loop_that_repeats_is_idle_until_its_next_run_between_its_turns_and_a_turn_that_begins_takes_it_away() {
    let mut talk = quiet_thread();
    begin(&mut talk, "look at the queue every five minutes");
    makes_a_cron(&mut talk, "toolu_c1", "7f3a9c21");
    end(&mut talk);
    assert_eq!(next_run_told(&talk.heard()), [true]);
    begin(&mut talk, "and tell me what you see");
    assert_eq!(next_run_told(&talk.heard()), [false], "a turn is at work");
    end(&mut talk);
    assert_eq!(next_run_told(&talk.heard()), [true], "the turn is over, and the loop is still there");
    talk.later(secs(2 * 24 * 3600));
    talk.ev(Ev::Tick);
    assert_eq!(next_run_told(&talk.heard()), Vec::<bool>::new(), "a loop that repeats goes on being waited for as long as the agent keeps it");
    begin(&mut talk, "stop looking");
    deletes_a_cron(&mut talk, "toolu_c2", "7f3a9c21");
    end(&mut talk);
    assert_eq!(next_run_told(&talk.heard()), [false], "the job is gone: nothing is to come");
}

#[test]
fn a_job_that_fires_once_makes_no_idling_until_the_next_run_for_its_time_of_day_is_not_read() {
    let mut talk = quiet_thread();
    begin(&mut talk, "a reminder");
    calls(&mut talk, "toolu_c1", "CronCreate", json!({"cron": "30 15 21 11 *", "prompt": "push the branch", "recurring": false}), "Scheduled one-shot job 5e5e5e5e.");
    end(&mut talk);
    assert_eq!(next_run_told(&talk.heard()), Vec::<bool>::new(), "its time of day is not read, so no moment could end the claim: the agent is kept, and nothing is said");
    assert!(!asks_to_sleep(&mut talk), "kept all the same");
}

#[test]
fn a_window_that_comes_late_is_told_that_the_thread_is_idle_until_its_next_run() {
    let mut talk = quiet_thread();
    begin(&mut talk, "look at the queue every five minutes");
    makes_a_cron(&mut talk, "toolu_c1", "7f3a9c21");
    end(&mut talk);
    talk.heard();
    talk.says(chat::Input::Resend);
    assert!(talk.heard().contains(&chat::Event::NextRun { on: true }), "a window that has none of it is told it again with the rest of the state");
    begin(&mut talk, "stop looking");
    deletes_a_cron(&mut talk, "toolu_c2", "7f3a9c21");
    end(&mut talk);
    talk.heard();
    talk.says(chat::Input::Resend);
    assert!(!talk.heard().contains(&chat::Event::NextRun { on: true }), "and not told it for a loop that is gone");
}
