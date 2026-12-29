//! The permission asks that three agents REALLY made on 2026-12-08, from the frames they sent (`real_asks/*.json`): Gemini CLI 0.72.1 in its mode `default`, Grok 1.0.106, and Droid 1.25.0 in
//! its mode `normal`, each asked to run a shell command and each turned down by its own option that says no. A file holds what the agent sent from the call that asked to the end of the turn,
//! and the answer that went back; the session's id, the folder and the model's name are scrubbed and nothing else is changed. What is read off them is the Thread's side: the options in the
//! agent's own words and order and what each of them does, the id that goes back, the way the turn ended (Gemini went on and answered, `end_turn`; Grok and Droid ended it `cancelled`), and the
//! row of the call that was turned down, which the agent says `failed` and the Thread tells as stopped. The card that the options make is `chat_ui::ask_card::real_asks_tests`. No agent runs.

use super::dialect_helpers::{say, state_of, thread_of};
use super::*;
use crate::activity;
use crate::vendors::VendorId;
use crate::wire::AgentState;

const GEMINI: &str = include_str!("real_asks/gemini-0.72.1-shell.json");
const GROK: &str = include_str!("real_asks/grok-1.0.106-bash.json");
const DROID: &str = include_str!("real_asks/droid-1.25.0-normal.json");

/// One recording: its frames in order, each with whether the agent sent it.
struct Real {
    vendor: VendorId,
    frames: Vec<(bool, Value)>,
}

impl Real {
    fn of(vendor: VendorId, text: &str) -> Real {
        let file: Value = serde_json::from_str(text).expect("a recording");
        let frames = file["frames"].as_array().expect("its frames").iter().map(|line| (line["from"] == "agent", line["frame"].clone())).collect();
        Real { vendor, frames }
    }

    /// The place of the ask among the frames.
    fn ask_at(&self) -> usize {
        self.frames.iter().position(|(_, frame)| frame["method"] == "session/request_permission").expect("the ask")
    }

    /// The ask as the agent sent it, and the answer that went back to it.
    fn ask_and_answer(&self) -> (&Value, &Value) {
        let at = self.ask_at();
        let answer = self.frames[at..].iter().find(|(agent, _)| !agent).expect("the answer that went back");
        (&self.frames[at].1, &answer.1)
    }
}

/// A frame as the Thread hears it: what the agent sent, except that the end of the turn carries the number that this Thread's prompt had.
fn hear(talk: &mut Talk, frame: &Value) {
    let mut frame = frame.clone();
    if frame.get("method").is_none() && frame.get("result").is_some() {
        frame["id"] = json!(last_prompt(talk));
    }
    talk.hears(frame);
}

/// A Thread of the agent whose recording it is, in the session that the frames are of, told to run a command, that has heard the frames as far as the ask.
fn asked(real: &Real) -> Talk {
    let mut talk = Talk::new(thread_of(real.vendor));
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": {}, "authMethods": []}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": real.frames[0].1["params"]["sessionId"]}}));
    talk.heard();
    say(&mut talk, "run it");
    for (_, frame) in &real.frames[..=real.ask_at()] {
        hear(&mut talk, frame);
    }
    talk
}

/// What each option of the ask that the Thread was told does, as the protocol words it.
fn ways_of(told: &[chat::Event]) -> Vec<String> {
    told.iter().rev().find_map(|event| if let chat::Event::Ask { shape, .. } = event { Some(shape.ways.clone()) } else { None }).expect("an ask")
}

/// What the Thread is told of the real ask: a permission about the command, its options in the agent's own words and order, each doing what the agent's kind says, and the Thread waiting on it.
fn the_ask_is(real: &Real, command: &str, offers: &[&str], ways: &[&str]) {
    let mut talk = asked(real);
    let told = talk.heard();
    let (_, what, title, listed) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Permission);
    assert!(title.contains(command), "the command is what is asked about: {title}");
    assert_eq!(listed, offers);
    assert_eq!(ways_of(&told), ways);
    assert_eq!(state_of(&talk), Some(AgentState::Waiting));
    // Nothing goes back before the person chooses.
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "{:?}", talk.sent_methods());
}

/// The ask turned down with the option that the recording was answered with, and the rest of the frames heard: that option goes back by the id the agent gave it, the turn ends the way
/// the agent ended it and never as a failure, and the call that was turned down is a row that was stopped, which is no failed call in what the Thread counts.
fn turning_it_down(real: &Real, ended: (chat::How, &str)) {
    let mut talk = asked(real);
    let mut told = talk.heard();
    let (ask, .., offers) = ask_of(&told);
    let (request, recorded) = real.ask_and_answer();
    let chosen = &recorded["result"]["outcome"]["optionId"];
    let choice = request["params"]["options"].as_array().expect("its options").iter().position(|option| option["optionId"] == *chosen).expect("an option of the ask");
    talk.says(chat::Input::Answer { ask, choice: Some(choice) });
    let sent = talk.sent.last().expect("an answer").clone();
    assert_eq!((&sent["id"], &sent["result"]), (&recorded["id"], &recorded["result"]), "the option goes back by the id that the agent gave it");
    for (agent, frame) in &real.frames[real.ask_at() + 1..] {
        if *agent {
            hear(&mut talk, frame);
        }
    }
    told.extend(talk.heard());
    assert!(told.contains(&chat::Event::Answered { id: ask, label: Some(offers[choice].clone()), ok: false }), "{told:?}");
    assert_eq!(dones(&told), [(ended.0, ended.1.to_string())], "{told:?}");
    assert_eq!(state_of(&talk), Some(AgentState::Done), "a turn that ended after a refusal is done, not failed");
    let mut log = chat::ChatLog::default();
    for event in told.iter().cloned() {
        log.apply(event);
    }
    let tool = log.items.iter().find_map(|item| if let chat::Item::Tool(tool) = item { Some(tool) } else { None }).expect("the call is a row of the Thread");
    assert_eq!(tool.state, chat::ToolState::Stopped, "the agent says the call `failed`; it never ran, because the person said no");
    assert!(!activity::went_badly(tool), "a call that was turned down is no failed call");
}

#[test]
fn the_real_ask_of_gemini_cli_is_its_three_options_in_its_words_and_order_each_doing_what_its_kind_says() {
    the_ask_is(&Real::of(VendorId::Gemini, GEMINI), "touch cursio-probe-1208.txt", &["Allow for this session", "Allow", "Reject"], &["allow_always", "allow_once", "reject_once"]);
}

#[test]
fn the_real_ask_of_grok_is_its_four_options_in_its_words_and_order_and_both_that_say_no_are_offered() {
    the_ask_is(
        &Real::of(VendorId::Grok, GROK),
        "mkdir probe_dir && rm -rf probe_dir",
        &["Yes, and don't ask again for bash commands", "Yes, proceed", "No, and tell Grok what to do differently", "No, and don't ask again for this command"],
        &["allow_always", "allow_once", "reject_once", "reject_always"],
    );
}

#[test]
fn the_real_ask_of_droid_is_its_three_options_in_its_words_and_order_and_the_one_that_says_always_names_what_it_will_do() {
    the_ask_is(
        &Real::of(VendorId::Droid, DROID),
        "mkdir probe_dir && rm -rf probe_dir",
        &["Allow", "Allow & auto-run medium risk commands", "No, cancel"],
        &["allow_once", "allow_always", "reject_once"],
    );
}

#[test]
fn a_command_turned_down_in_gemini_cli_is_a_stopped_row_in_a_turn_that_went_on_and_ended_fine() {
    // Gemini CLI says the call `failed` (`Tool "run_shell_command" was canceled by the user.`), answers in words and ends the turn `end_turn`.
    turning_it_down(&Real::of(VendorId::Gemini, GEMINI), (chat::How::Fine, "done"));
}

#[test]
fn a_command_turned_down_in_grok_is_a_stopped_row_in_a_turn_that_ended_cancelled_and_not_failed() {
    // Grok says the call `failed` (`User rejected the execution`, `toolNotRun: rejected`) and ends the turn `cancelled`, with the category `PermissionRejected` in its own notice.
    turning_it_down(&Real::of(VendorId::Grok, GROK), (chat::How::Stopped, "cancelled"));
}

#[test]
fn a_command_turned_down_in_droid_is_a_stopped_row_in_a_turn_that_ended_cancelled_and_not_failed() {
    // Droid says the call `failed` (`Tool execution cancelled by user`) and ends the turn `cancelled`.
    turning_it_down(&Real::of(VendorId::Droid, DROID), (chat::How::Stopped, "cancelled"));
}

#[test]
fn every_option_of_the_three_real_asks_goes_back_by_the_id_its_agent_gave_it_the_ones_that_say_always_or_never_too() {
    let table = vec![
        (Real::of(VendorId::Gemini, GEMINI), vec!["proceed_always", "proceed_once", "cancel"]),
        (Real::of(VendorId::Grok, GROK), vec!["always-allow", "allow-once", "reject-once", "reject-always"]),
        (Real::of(VendorId::Droid, DROID), vec!["proceed_once", "proceed_always", "cancel"]),
    ];
    for (real, ids) in table {
        for (at, id) in ids.iter().enumerate() {
            let mut talk = asked(&real);
            let (ask, ..) = ask_of(&talk.heard());
            talk.says(chat::Input::Answer { ask, choice: Some(at) });
            let sent = talk.sent.last().expect("an answer");
            assert_eq!(sent["result"]["outcome"], json!({"outcome": "selected", "optionId": id}), "option {at} of {:?}", real.vendor);
        }
    }
}

#[test]
fn a_call_that_failed_with_nobody_turning_it_down_stays_a_failed_row_and_one_that_was_let_go_of_is_stopped() {
    let options = [("proceed_once", "Allow", "allow_once"), ("proceed_always", "Allow & auto-run medium risk commands", "allow_always"), ("cancel", "No, cancel", "reject_once")];
    let fails = |talk: &mut Talk, id: &str| {
        talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "failed",
            "content": [{"type": "content", "content": {"type": "text", "text": "Error: it did not work"}}]}));
    };
    let mut talk = Talk::new(thread_of(VendorId::Droid));
    talk.up();
    talk.heard();
    say(&mut talk, "run three");
    let mut told = talk.heard();
    // Allowed, and failed by itself.
    talk.update(call("c1", "make one", "execute", "pending"));
    talk.hears(permission_request(10, "c1", &options));
    told.extend(talk.heard());
    let (ask, ..) = ask_of(&told);
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    fails(&mut talk, "c1");
    // Failed with no ask at all.
    talk.update(call("c2", "make two", "execute", "pending"));
    fails(&mut talk, "c2");
    // Asked, and let go of with no answer: the agent is told the option that says no, and that call is turned down.
    talk.update(call("c3", "make three", "execute", "pending"));
    talk.hears(permission_request(11, "c3", &options));
    told.extend(talk.heard());
    let (ask, ..) = ask_of(&told);
    talk.says(chat::Input::Answer { ask, choice: None });
    fails(&mut talk, "c3");
    told.extend(talk.heard());
    let mut log = chat::ChatLog::default();
    for event in told.iter().cloned() {
        log.apply(event);
    }
    let rows: Vec<(String, chat::ToolState)> = log.items.iter().filter_map(|item| if let chat::Item::Tool(tool) = item { Some((tool.id.clone(), tool.state)) } else { None }).collect();
    assert_eq!(rows, [("c1".to_string(), chat::ToolState::Failed), ("c2".to_string(), chat::ToolState::Failed), ("c3".to_string(), chat::ToolState::Stopped)]);
}
