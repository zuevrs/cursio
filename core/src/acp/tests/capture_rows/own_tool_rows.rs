//! The rows of the tools that an agent has of its own and that the window has no card for, from what the agents really sent (`../captures/`): what the row names, and what the question that asks
//! leave for the call says. The words are the window's and are not pinned; what is held is WHICH names and titles a row and a question are made of.

use super::*;
use crate::vendors::reword::HelperFrame;
use serde_json::{Value, json};

/// The update that told the call `id` to the Thread, where the recording has one.
fn told(step: &Step, id: &str) -> Option<Value> {
    match step {
        Step::Agent(line) if line["params"]["update"]["sessionUpdate"] == "tool_call" && line["params"]["update"]["toolCallId"] == id => Some(line["params"]["update"].clone()),
        _ => None,
    }
}

/// The agent's request to be let make the call told by `call`, as the recording's own request for another of its calls is made: the same shape of the call (`pending`), the same offers.
fn request_for(steps: &[Step], call: &Value) -> Value {
    let offers = steps
        .iter()
        .find_map(|step| match step {
            Step::Agent(line) if line["method"] == "session/request_permission" => Some(line["params"]["options"].clone()),
            _ => None,
        })
        .expect("the recording has a request of the agent's own, whose offers the new one takes");
    let mut asking = call.clone();
    asking["status"] = json!("pending");
    json!({"jsonrpc": "2.0", "method": "session/request_permission", "params": {"sessionId": "S1", "toolCall": asking, "options": offers}, "id": "90"})
}

/// The row of the call `id`, as the Thread has it.
fn row<'a>(rig: &'a Rig, id: &str) -> &'a chat::Tool {
    let rows = rows_of(&rig.log);
    row_for(&rows, id).unwrap_or_else(|| panic!("the recording has no row {id}"))
}

/// What the row of a call names, as the Thread draws it.
fn named(rig: &Rig, id: &str) -> String {
    let row = row(rig, id);
    crate::chat_tools::said(row, row.state).object
}

#[test]
fn hermes_looking_at_an_image_is_the_read_of_that_image_with_its_question_and_without_the_end_line_of_its_tool() {
    let steps = steps_of(&read("hermes-1.0.0-image"));
    let call = steps.iter().find_map(|step| told(step, "T1")).expect("the recording tells the call that looks at the image");
    // What the call was given is the text of its first telling: the image and the question that was asked of it.
    let given: Value = serde_json::from_str(call["content"][0]["content"]["text"].as_str().expect("the first telling has words")).expect("the words are what the call was given");
    let (image, question) = (given["image_url"].as_str().expect("the image"), given["question"].as_str().expect("the question"));
    let mut rig = Rig::new(VendorId::Hermes, None);
    rig.run(&steps);
    let tool = row(&rig, "T1");
    // The row is the read of the image that every agent's read of a file is: the image is what it names, and no name of the agent's own tool is in it.
    assert_eq!((tool.kind.as_str(), tool.title.as_str()), ("read", format!("Read {image}").as_str()));
    assert_eq!(crate::chat_tools::said(tool, tool.state).object, image);
    // Its card says the question, and neither the JSON that the call was given nor the line that ends the call.
    let shown = format!("{:?} {:?}", tool.details, tool.whole);
    assert!(shown.contains(question), "the question is in the card: {shown}");
    for left_out in ["vision_analyze", "image_url", "completed"] {
        assert!(!shown.contains(left_out), "{left_out} is not in the card: {shown}");
    }
}

/// The first frame of a call as Hermes Agent sends one that looks at an image (SEEN on 1.0.0): the title has the question in it, and the words are the JSON of what the call was given.
fn looking(kind: &str, title: &str, words: &str) -> Value {
    json!({"sessionUpdate": "tool_call", "toolCallId": "T1", "title": title, "kind": kind, "locations": [],
        "content": [{"type": "content", "content": {"type": "text", "text": words}}]})
}

/// What the card of Hermes Agent makes of a frame, where it makes anything of it.
fn hermes_makes(frame: &Value) -> Option<Value> {
    match VendorId::Hermes.spec().acp_quirks.helper_frame(frame, None)? {
        HelperFrame::Said { update, .. } => Some(update),
        other => panic!("a call that looks at an image is no helper's frame: {other:?}"),
    }
}

const LOOKED_AT: &str = r#"{"image_url": "/tmp/work/a.png", "question": "What is it?"}"#;

#[test]
fn the_first_frame_of_a_call_that_looks_at_an_image_is_the_read_of_it_and_one_that_only_looks_like_it_is_left_as_it_came() {
    let title = "vision_analyze: What is it?";
    // The image is what the row names and the question is what its card says: the words are no longer the JSON that the call was given.
    let made = hermes_makes(&looking("read", title, LOOKED_AT)).expect("the first frame of such a call");
    assert_eq!(made["title"], "Read /tmp/work/a.png");
    assert_eq!(made["content"], json!([{"type": "content", "content": {"type": "text", "text": "What is it?"}}]));
    assert_eq!((made["toolCallId"].as_str(), made["kind"].as_str(), made["sessionUpdate"].as_str()), (Some("T1"), Some("read"), Some("tool_call")));
    // Space round the image and the question is not said, and a call that was given no question has no words but its image.
    let made = hermes_makes(&looking("read", title, r#"{"image_url": " /tmp/work/a.png ", "question": "  Is it a cat?\n"}"#)).expect("the same call");
    assert_eq!((made["title"].as_str(), made["content"][0]["content"]["text"].as_str()), (Some("Read /tmp/work/a.png"), Some("Is it a cat?")));
    for none in [r#"{"image_url": "/tmp/work/a.png"}"#, r#"{"image_url": "/tmp/work/a.png", "question": "  "}"#] {
        let made = hermes_makes(&looking("read", title, none)).expect("a call that was given no question");
        assert_eq!(made["title"], "Read /tmp/work/a.png");
        assert!(made.get("content").is_none(), "{none}: no words are left of it: {made}");
    }
    // Left as it came: words that are no JSON of what a call was given, one that names no image, and an image that is no file to name (a line break ends a title).
    for words in ["What is it?", "[\"/tmp/work/a.png\"]", r#"{"question": "What is it?"}"#, r#"{"image_url": 3}"#, r#"{"image_url": "  "}"#, "{\"image_url\": \"/tmp/a\\nb.png\"}"] {
        assert_eq!(hermes_makes(&looking("read", title, words)), None, "{words}");
    }
    // Another kind of call, the title of the agent's read of a file, and a frame that is no first frame.
    assert_eq!(hermes_makes(&looking("other", title, LOOKED_AT)), None);
    assert_eq!(hermes_makes(&looking("read", "read_file: a.png", LOOKED_AT)), None);
    let mut later = looking("read", title, LOOKED_AT);
    later["sessionUpdate"] = json!("tool_call_update");
    assert_eq!(hermes_makes(&later), None);
}

#[test]
fn the_end_of_a_call_that_looked_at_an_image_has_no_words_and_any_other_end_is_left_as_it_came() {
    let ended = |blocks: Value| json!({"sessionUpdate": "tool_call_update", "toolCallId": "T1", "kind": "read", "status": "completed", "content": blocks});
    let line = json!({"type": "content", "content": {"type": "text", "text": "\u{2705} vision_analyze completed"}});
    // The line that says it is over is no words of the card, and the call keeps those that it stood with: the update has no `content` to take them away (an empty list would).
    let made = hermes_makes(&ended(json!([line]))).expect("the end of such a call");
    assert!(made.get("content").is_none(), "{made}");
    assert_eq!((made["toolCallId"].as_str(), made["status"].as_str(), made["kind"].as_str()), (Some("T1"), Some("completed"), Some("read")));
    // The same words as a bare block, with space round them.
    let bare = json!({"type": "text", "text": " \u{2705} vision_analyze completed\n"});
    assert!(hermes_makes(&ended(json!([bare]))).is_some());
    // Left as it came: another tool's end, a read that gave words back, the same words next to others, no words at all, and the line in a frame that is no end.
    let other = json!({"type": "content", "content": {"type": "text", "text": "\u{2705} read_file completed"}});
    let words = json!({"type": "content", "content": {"type": "text", "text": "1 line of notes"}});
    for blocks in [json!([other]), json!([words]), json!([line, words]), json!([line, line]), json!([]), json!(null)] {
        assert_eq!(hermes_makes(&ended(blocks.clone())), None, "{blocks}");
    }
    let mut begun = ended(json!([line]));
    begun["sessionUpdate"] = json!("tool_call");
    assert_eq!(hermes_makes(&begun), None);
}

#[test]
fn antigravitys_own_tool_is_named_once_in_its_row_and_its_question_keeps_the_title_that_the_agent_gave() {
    // T1 is a command and T2 the tool `schedule`, which comes as a call of the kind `other` titled `Run schedule`.
    let steps = steps_of(&read("antigravity-1.5.14-run-and-schedule"));
    let at = steps.iter().position(|step| told(step, "T2").is_some()).expect("the recording tells the call of the agent's own tool");
    let call = told(&steps[at], "T2").unwrap();
    let (tool, title) = (call["name"].as_str().expect("the agent names its tool").to_string(), call["title"].as_str().expect("and titles the call").to_string());
    assert_eq!(call["kind"], "other");
    assert_eq!(title, format!("Run {tool}"), "the title is the agent's `Run` and the name of its tool");

    let mut rig = Rig::new(VendorId::Antigravity, None);
    for step in &steps[..=at] {
        rig.play(step);
    }
    // The agent asks leave for the call: the question is the title as it was given, so that the person reads what the agent says it is about to do.
    rig.play(&Step::Agent(request_for(&steps, &call)));
    let ask = rig.log.asked().expect("the request is a question that waits for the person");
    assert_eq!(ask.title.trim_end_matches('?').trim(), title, "the question keeps the agent's title");
    // The row of the call names the tool, once: no `Run` of the agent's is left in it.
    assert_eq!(named(&rig, "T2"), tool, "the row names the tool");
    // What the rest of the turn tells changes neither.
    for step in &steps[at + 1..] {
        rig.play(step);
    }
    assert_eq!(named(&rig, "T2"), tool, "the row names the tool when the turn is over");
    // The call itself is told by the title that the agent gave: the question is paired with its row by that title.
    assert_eq!(row(&rig, "T2").title, title, "the title of the call is as the agent gave it");
}
