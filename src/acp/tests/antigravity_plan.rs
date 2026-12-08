//! The plan that Antigravity's `plan` mode writes as a FILE and asks nothing about, through the engine (`VendorAcpQuirks::plan_in_file`, `engine/plan_file.rs`). The frames are the shape that a real run of
//! its `plan` mode sent: no plan update and no permission, a `write_file` into `brain/ID/` whose input has `ArtifactMetadata.RequestFeedback` and `Content`, and words that say that the person can
//! hit Proceed on the plan. What these scenes ASSUME is what the agent does after `Proceed`: that it builds the plan from the words `Proceed with the plan.`, and whether it needs `session/set_mode` first
//! (only a real run of the agent can say, and no test starts one).

use super::antigravity::{ends_with, rows_of, says, signed_in};
use super::*;

const PLAN_FILE: &str = "/home/someone/.gemini/antigravity-cli/brain/7c1b2d/plan-hello-txt.md";
const PLAN: &str = "# Plan: hello.txt\n\n1. Make the file\n2. Say so\n";
const WORDS: &str = "You can hit Proceed on the plan.";
const PROCEED_WORDS: &str = "Proceed with the plan.";

fn plan_input(feedback: bool) -> Value {
    json!({"ArtifactMetadata": {"RequestFeedback": feedback, "UserFacing": true, "Summary": "Plan to make hello.txt"}, "Content": PLAN})
}

/// The frames of a call that writes a file, in the way that Antigravity sends one: its `name` and `args` beside the usual fields, and the input in `rawInput`.
fn writes(talk: &mut Talk, call: &str, tool: &str, path: &str, input: &Value) {
    for (kind, status) in [("tool_call", "in_progress"), ("tool_call_update", "completed")] {
        talk.update(json!({"sessionUpdate": kind, "toolCallId": call, "name": tool, "args": input, "status": status, "kind": "edit",
            "title": format!("File {path}"), "locations": [{"path": path}], "rawInput": input}));
    }
}

/// The person puts the Thread in a mode, and the agent answers the change.
fn into(talk: &mut Talk, mode: &str) {
    talk.says(chat::Input::Set { id: "mode".into(), value: mode.into() });
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {}}));
}

/// A turn in which the agent writes its plan to its file, says its words and ends it well: what a window was told of it.
fn plans(talk: &mut Talk) -> Vec<chat::Event> {
    says(talk, "plan the change");
    writes(talk, "w1", "write_file", PLAN_FILE, &plan_input(true));
    talk.update(said(WORDS));
    ends_with(talk, "end_turn");
    talk.heard()
}

/// What went to the agent after `from`, by method (an answer says `(answer)`).
fn methods_since(talk: &Talk, from: usize) -> Vec<String> {
    talk.sent[from..].iter().map(|value| text(value, "method").unwrap_or("(answer)").to_string()).collect()
}

/// That nothing of the card's was sent to the agent as an answer: it never asked anything.
fn nothing_answered_of_the_card(talk: &Talk) {
    assert!(talk.sent.iter().all(|line| !line["id"].as_str().is_some_and(|id| id.starts_with("cursio-plan-"))), "{:?}", talk.sent);
}

#[test]
fn the_plan_is_its_words_and_the_file_has_no_row_and_the_turn_ends_with_a_card_of_one_button() {
    let mut talk = signed_in();
    talk.heard();
    let told = plans(&mut talk);
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text.contains("1. Make the file") && text.contains("# Plan: hello.txt"))),
        "the plan is told as the agent's words, whole: {told:?}"
    );
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text.contains("brain/") || text.contains("plan-hello-txt.md"))), "no path of the agent's own folder is said: {told:?}");
    assert!(!rows_of(told.clone()).contains(&"call"), "the file has no row of its own: {:?}", rows_of(told.clone()));
    let (_, what, title, offers) = ask_of(&told);
    assert_eq!((what, title.as_str(), offers), (chat::AskKind::Plan, "Plan: hello.txt", vec!["Proceed".to_string()]));
    assert!(!talk.asks_is_empty(), "the card waits for the person");
    nothing_answered_of_the_card(&talk);
}

#[test]
fn proceed_in_plan_mode_goes_out_of_plan_into_the_mode_before_it_and_says_the_words() {
    let mut talk = signed_in();
    talk.heard();
    into(&mut talk, "plan");
    let told = plans(&mut talk);
    let (ask, ..) = ask_of(&told);
    let from = talk.sent.len();
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(methods_since(&talk, from), ["session/set_mode", "session/prompt"], "out of plan first, and then the words");
    assert_eq!(talk.sent[from]["params"]["modeId"], "default", "the mode that the Thread was in before it went to plan");
    assert_eq!(talk.sent[from]["params"]["sessionId"], "s1");
    assert_eq!(prompts_sent(&talk).last().map(String::as_str), Some(PROCEED_WORDS));
    nothing_answered_of_the_card(&talk);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Answered { id, ok: true, .. } if *id == ask)), "the card is answered: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, queued: false, .. } if text == PROCEED_WORDS)), "the words are the person's message: {told:?}");
    assert_eq!(settings_told(&told).into_iter().find(|setting| setting.id == "mode").map(|setting| setting.current).as_deref(), Some("default"), "the window is told that the Thread is out of plan");
    assert!(talk.asks_is_empty());
}

#[test]
fn the_mode_that_it_goes_back_to_is_the_one_the_thread_had_and_not_the_first_of_the_list() {
    let mut talk = signed_in();
    talk.heard();
    into(&mut talk, "accept-edits");
    into(&mut talk, "plan");
    let (ask, ..) = ask_of(&plans(&mut talk));
    let from = talk.sent.len();
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(methods_since(&talk, from), ["session/set_mode", "session/prompt"]);
    assert_eq!(talk.sent[from]["params"]["modeId"], "accept-edits");
}

#[test]
fn a_thread_that_began_in_plan_goes_to_the_first_mode_of_the_agents_own_list_that_is_not_plan() {
    // The Thread was never seen to go to plan (it came back in it): there is no mode before it, and the agent's own list says where to go.
    let mut talk = Talk::new(super::antigravity::agy());
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "Antigravity ACP Server", "version": "1.5.11"}, "agentCapabilities": {}, "authMethods": []}}));
    let listed: Vec<Value> = ["plan", "accept-edits", "default"].iter().map(|mode| json!({"id": mode, "name": mode})).collect();
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1", "modes": {"currentModeId": "plan", "availableModes": listed}}}));
    talk.heard();
    let (ask, ..) = ask_of(&plans(&mut talk));
    let from = talk.sent.len();
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(methods_since(&talk, from), ["session/set_mode", "session/prompt"]);
    assert_eq!(talk.sent[from]["params"]["modeId"], "accept-edits", "the first that is not plan, in the order that the agent listed them");
}

#[test]
fn a_thread_that_is_not_in_plan_only_says_the_words() {
    let mut talk = signed_in();
    talk.heard();
    let (ask, ..) = ask_of(&plans(&mut talk));
    let from = talk.sent.len();
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(methods_since(&talk, from), ["session/prompt"], "no change of mode is asked");
    assert_eq!(prompts_sent(&talk).last().map(String::as_str), Some(PROCEED_WORDS));
    nothing_answered_of_the_card(&talk);
}

#[test]
fn a_card_that_is_let_go_of_sends_nothing_and_leaves_the_thread_where_it_was() {
    let mut talk = signed_in();
    talk.heard();
    into(&mut talk, "plan");
    let (ask, ..) = ask_of(&plans(&mut talk));
    let from = talk.sent.len();
    talk.says(chat::Input::Answer { ask, choice: None });
    assert_eq!(methods_since(&talk, from), Vec::<String>::new(), "nothing goes to the agent: it asked nothing, and Proceed was not pressed");
    assert!(talk.asks_is_empty());
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Answered { id, ok: false, .. } if *id == ask)), "{told:?}");
    nothing_answered_of_the_card(&talk);
    // Still in plan: the person may answer the plan with words.
    says(&mut talk, "make step 2 shorter");
    assert_eq!(methods_since(&talk, from), ["session/prompt"]);
}

#[test]
fn a_message_that_is_sent_instead_puts_the_card_away_and_is_the_only_thing_sent() {
    let mut talk = signed_in();
    talk.heard();
    into(&mut talk, "plan");
    let (ask, ..) = ask_of(&plans(&mut talk));
    let from = talk.sent.len();
    says(&mut talk, "make step 2 shorter");
    assert_eq!(methods_since(&talk, from), ["session/prompt"], "the person's own words, and no change of mode");
    assert_eq!(prompts_sent(&talk).last().map(String::as_str), Some("make step 2 shorter"));
    assert!(talk.asks_is_empty(), "the card does not wait through a turn");
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Answered { id, label: None, ok: false } if *id == ask)), "the window drops the card: {told:?}");
    nothing_answered_of_the_card(&talk);
    // The turn that follows ends with no plan written: no card is asked again.
    talk.update(said("Step 2 is shorter now."));
    ends_with(&mut talk, "end_turn");
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Ask { .. })));
}

#[test]
fn a_turn_that_was_stopped_or_failed_asks_nothing() {
    for how in ["cancelled", "failed"] {
        let mut talk = signed_in();
        talk.heard();
        says(&mut talk, "plan the change");
        writes(&mut talk, "w1", "write_file", PLAN_FILE, &plan_input(true));
        if how == "cancelled" {
            ends_with(&mut talk, "cancelled");
        } else {
            let id = last_prompt(&talk);
            talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Something broke inside the agent"}}));
        }
        let told = talk.heard();
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "{how}: {told:?}");
        assert!(talk.asks_is_empty(), "{how}");
    }
}

/// Mended to the new fact (the card follows the agent's own flag and folder, not a `plan-*.md` name): a real run saved its plan as `create-hello-plan.md` and the Thread drew an ordinary file row with nothing
/// to press. A plan under any name in the agent's own folder is the plan's words, with no row for its file and the card of one button.
#[test]
fn a_plan_that_the_agent_named_in_another_way_is_asked_about_all_the_same() {
    for name in ["create-hello-plan.md", "implementation_plan.md", "notes.md"] {
        let path = format!("/home/someone/.gemini/antigravity-cli/brain/7c1b2d/{name}");
        let mut talk = signed_in();
        talk.heard();
        says(&mut talk, "plan the change");
        writes(&mut talk, "w1", "write_file", &path, &plan_input(true));
        talk.update(said(WORDS));
        ends_with(&mut talk, "end_turn");
        let told = talk.heard();
        assert!(!rows_of(told.clone()).contains(&"call"), "{name}: the file has no row of its own: {told:?}");
        assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text.contains("1. Make the file"))), "{name}: the plan is told as the agent's words: {told:?}");
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text.contains("brain/") || text.contains(name))), "{name}: no path of the agent's own folder is said: {told:?}");
        let (_, what, title, offers) = ask_of(&told);
        assert_eq!((what, title.as_str(), offers), (chat::AskKind::Plan, "Plan: hello.txt", vec!["Proceed".to_string()]), "{name}");
        assert!(!talk.asks_is_empty(), "{name}: the card waits for the person");
        nothing_answered_of_the_card(&talk);
    }
}

#[test]
fn every_other_write_is_still_a_row_of_a_file_and_asks_nothing() {
    // Mended to the new fact: `notes.md` in the agent's own folder was "a file that is not a plan" here, refused for its name, and is a plan now (the test above); the walkthrough that the agent writes
    // after its work, with the flag false, is the real shape of a write in that folder that is not.
    let shapes = [
        ("a feedback that is false", "write_file", PLAN_FILE, plan_input(false)),
        ("a file that is not in its own folder", "write_file", "/work/project/plan-hello-txt.md", plan_input(true)),
        ("a walkthrough, which is written with the flag false", "write_file", "/home/someone/.gemini/antigravity-cli/brain/7c1b2d/walkthrough.md", plan_input(false)),
        ("another tool", "write_to_file", PLAN_FILE, plan_input(true)),
        ("a write with no metadata", "write_file", PLAN_FILE, json!({"Content": PLAN})),
    ];
    for (what, tool, path, input) in shapes {
        let mut talk = signed_in();
        talk.heard();
        says(&mut talk, "write it");
        writes(&mut talk, "w1", tool, path, &input);
        talk.update(said("Done."));
        ends_with(&mut talk, "end_turn");
        let told = talk.heard();
        assert!(rows_of(told.clone()).contains(&"call"), "{what}: the write is a row: {told:?}");
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "{what}: nothing is asked: {told:?}");
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text.contains("1. Make the file"))), "{what}: its content is not drawn as a plan: {told:?}");
        assert!(talk.asks_is_empty(), "{what}");
    }
}

#[test]
fn a_plan_that_is_written_again_in_the_turn_is_asked_about_once_by_its_last_words() {
    let mut talk = signed_in();
    talk.heard();
    says(&mut talk, "plan the change");
    writes(&mut talk, "w1", "write_file", PLAN_FILE, &plan_input(true));
    let second = json!({"ArtifactMetadata": {"RequestFeedback": true}, "Content": "# Plan: hello.txt, shorter\n\n1. Make the file\n"});
    writes(&mut talk, "w2", "write_file", PLAN_FILE, &second);
    talk.update(said(WORDS));
    ends_with(&mut talk, "end_turn");
    let told = talk.heard();
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::Ask { .. })).count(), 1, "{told:?}");
    assert_eq!(ask_of(&told).2, "Plan: hello.txt, shorter");
}

#[test]
fn a_plan_whose_input_is_said_after_the_call_began_still_asks_and_its_row_ends_as_a_row_does() {
    let mut talk = signed_in();
    talk.heard();
    says(&mut talk, "plan the change");
    // The first frame names the file and says no input; the input comes with the end. The row was told by then, and is not taken back.
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "w1", "name": "write_file", "status": "in_progress", "kind": "edit",
        "title": format!("File {PLAN_FILE}"), "locations": [{"path": PLAN_FILE}]}));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "w1", "name": "write_file", "status": "completed", "rawInput": plan_input(true)}));
    talk.update(said(WORDS));
    ends_with(&mut talk, "end_turn");
    let told = talk.heard();
    let rows = rows_of(told.clone());
    assert!(rows.contains(&"call"), "the row that was told stays: {rows:?}");
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Done { .. })) && told.iter().filter(|event| matches!(event, chat::Event::Said { text, .. } if text.contains("1. Make the file"))).count() == 1,
        "the plan is told once: {told:?}"
    );
    assert_eq!(ask_of(&told).1, chat::AskKind::Plan);
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolEnded { ok: true, .. })), "the row of the file ends well: {told:?}");
}
