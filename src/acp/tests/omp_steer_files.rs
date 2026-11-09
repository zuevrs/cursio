//! A message with a file that is sent with "Send now" to omp (b478, fix151; b441 looked at Claude Code and Codex, `steer_files.rs`, and not at omp).
//! omp takes a message into the turn that is at work by its own queue: the words of the message wait in it (`omp/follow_up`) and "Send now"
//! moves them into the turn (`omp/promote_queued_message`). Both carry the words and nothing else, so a file that went with them was dropped
//! without a word while the Thread showed the message as sent with it. A message with a file goes the way that every agent has: the turn is
//! stopped and the message goes as a prompt with its file, and the copy of its words in omp's queue is taken out first so that omp does not
//! run it a second time. A stand-in agent, never a real one.

#[cfg(unix)]
use super::hostile::ends_turn;
use super::*;

/// A text file in a folder of this run's own, and its path as the window says it.
fn a_note(folder: &str) -> String {
    let dir = crate::testkit::scratch::fresh(folder);
    let path = dir.join("notes.txt");
    std::fs::write(&path, "the plan\n").unwrap();
    path.to_string_lossy().into_owned()
}

/// A Thread with omp at work on `first` (the request has the id 3).
fn omp_at_work() -> Talk {
    let command = ["omp", "--mode", "rpc"].iter().map(|word| word.to_string()).collect();
    let mut talk = Talk::new(Options { command, omp_rpc: true, prompt: Some("first".into()), ..chatty() });
    talk.up();
    assert_eq!(prompts_sent(&talk), ["first"]);
    talk
}

/// What was sent to omp that names `needle`: the method of each such frame, in the order they went.
#[cfg(unix)]
fn frames_with(talk: &Talk, needle: &str) -> Vec<String> {
    talk.sent
        .iter()
        .filter(|line| line.to_string().contains(needle))
        .map(|line| line["method"].as_str().unwrap_or("(answer)").to_string())
        .collect()
}

/// The turn that is at work ends, as omp ends it after a stop (`cancelled`) or by itself (`end_turn`).
fn turn_over(talk: &mut Talk, stopped: bool) {
    let reason = if stopped { "cancelled" } else { "end_turn" };
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": reason}}));
}

fn method_of(line: &Value) -> &str {
    line["method"].as_str().unwrap_or("(answer)")
}

#[cfg(unix)]
#[test]
fn an_omp_send_now_with_a_file_reaches_the_agent_with_its_file() {
    let file = a_note("omp-steer-files");
    let mut talk = omp_at_work();
    talk.says(chat::Input::Say { text: "read these notes".into(), files: vec![file.clone()] });
    talk.heard();
    talk.says(chat::Input::SendNow { at: 0, text: "read these notes".into() });
    // Whichever way the message goes, omp has the file with it, and the message goes once: a message that is stopped for and sent is the turn
    // that comes next, and one that is taken into the turn lets the turn end by itself.
    let stopped = talk.sent.iter().any(|line| line["method"] == "session/cancel");
    turn_over(&mut talk, stopped);
    let carried = frames_with(&talk, &file);
    assert_eq!(carried, ["session/prompt"], "the file goes with the words, in the one prompt: {:?}", talk.sent_methods());
    let said = prompts_sent(&talk).iter().filter(|words| words.contains("read these notes")).count();
    let promoted = talk.sent.iter().filter(|line| line["method"] == "omp/promote_queued_message").count();
    assert_eq!(said + promoted, 1, "the message goes once: {:?}", talk.sent_methods());
    assert_eq!(promoted, 0, "its words are not promoted in omp's queue, which would run them without the file");
}

#[test]
fn the_words_of_that_message_leave_omps_own_queue_before_the_prompt_that_carries_the_file() {
    let file = a_note("omp-steer-files-queue");
    let mut talk = omp_at_work();
    talk.says(chat::Input::Say { text: "read these notes".into(), files: vec![file.clone()] });
    talk.heard();
    // omp holds the words, as it does of every message that waits behind its turn.
    assert!(
        talk.sent.iter().any(|line| line["method"] == "omp/follow_up" && line["params"]["message"] == "read these notes"),
        "{:?}",
        talk.sent_methods()
    );
    talk.says(chat::Input::SendNow { at: 0, text: "read these notes".into() });
    turn_over(&mut talk, true);
    let methods: Vec<&str> = talk.sent.iter().map(method_of).collect();
    let removed = talk
        .sent
        .iter()
        .position(|line| line["method"] == "omp/remove_queued_message" && line["params"]["message"] == "read these notes")
        .unwrap_or_else(|| panic!("the copy of the words in omp's queue is taken out: {methods:?}"));
    let prompted = talk.sent.iter().rposition(|line| line["method"] == "session/prompt").unwrap();
    assert!(removed < prompted, "it is taken out before the prompt, or omp would run it after: {methods:?}");
    assert_eq!(talk.sent.iter().filter(|line| line["method"] == "session/prompt").count(), 2, "{methods:?}");
}

#[cfg(unix)]
#[test]
fn a_message_with_a_file_whose_turn_ended_before_omp_took_it_goes_with_its_file_and_not_twice() {
    // The turn ends by itself while the message still waits in the Thread's queue and its words are still in omp's own: the file goes with the
    // prompt, and the words are taken out of omp's queue, which has no other way to know that they were said.
    let file = a_note("omp-steer-files-ended");
    let mut talk = omp_at_work();
    talk.says(chat::Input::Say { text: "read these notes".into(), files: vec![file.clone()] });
    talk.heard();
    ends_turn(&mut talk, 3);
    assert_eq!(frames_with(&talk, &file), ["session/prompt"], "{:?}", talk.sent_methods());
    let removed = talk
        .sent
        .iter()
        .filter(|line| line["method"] == "omp/remove_queued_message" && line["params"]["message"] == "read these notes")
        .count();
    assert_eq!(removed, 1, "{:?}", talk.sent_methods());
}

#[test]
fn an_omp_send_now_with_no_file_is_still_taken_into_the_turn() {
    // What it was: the words are promoted in omp's own queue, the turn is not stopped, and nothing is sent as a prompt.
    let mut talk = omp_at_work();
    talk.says(chat::Input::Say { text: "steer omp".into(), files: vec![] });
    talk.heard();
    talk.says(chat::Input::SendNow { at: 0, text: "steer omp".into() });
    let methods = talk.sent_methods();
    assert_eq!(methods.iter().filter(|method| *method == "omp/promote_queued_message").count(), 1, "{methods:?}");
    assert_eq!(methods.iter().filter(|method| *method == "session/cancel").count(), 0, "{methods:?}");
    assert_eq!(prompts_sent(&talk), ["first"], "it is not sent as a prompt: the turn takes it in");
    assert!(!methods.iter().any(|method| method == "omp/remove_queued_message"), "{methods:?}");
}

// ---- in a compaction: which way a steer goes

fn compaction(status: &str) -> Value {
    json!({"sessionUpdate": "compaction_update", "compactionId": "c1", "status": status})
}

#[test]
fn an_omp_send_now_in_a_compaction_that_began_in_the_turn_is_the_steer_and_is_never_held() {
    // The message is taken into omp's queue when it is said and moved into the turn when it is pressed, whatever omp does with its context:
    // what holds a message back for a compaction (`compaction.rs`) is the Thread's own queue and a Thread at rest, and this is neither.
    let mut talk = omp_at_work();
    talk.update(compaction("in_progress"));
    talk.says(chat::Input::Say { text: "steer omp".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: "steer omp".into() });
    let methods = talk.sent_methods();
    assert_eq!(methods.iter().filter(|method| *method == "omp/promote_queued_message").count(), 1, "{methods:?}");
    assert_eq!(methods.iter().filter(|method| *method == "session/cancel").count(), 0, "{methods:?}");
    assert_eq!(prompts_sent(&talk), ["first"], "{methods:?}");
}

#[cfg(unix)]
#[test]
fn an_omp_send_now_with_a_file_in_a_compaction_that_began_in_the_turn_is_stopped_for_and_sent_with_the_file() {
    // The file makes it the other way, as it does outside a compaction, and a compaction that began inside the turn does not hold the person's word.
    let file = a_note("omp-steer-files-compacting");
    let mut talk = omp_at_work();
    talk.update(compaction("in_progress"));
    talk.says(chat::Input::Say { text: "read these notes".into(), files: vec![file.clone()] });
    talk.says(chat::Input::SendNow { at: 0, text: "read these notes".into() });
    assert!(talk.sent.iter().any(|line| line["method"] == "session/cancel"), "{:?}", talk.sent_methods());
    turn_over(&mut talk, true);
    assert_eq!(frames_with(&talk, &file), ["session/prompt"], "{:?}", talk.sent_methods());
}
