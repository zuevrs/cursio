//! What the bridge does with each `extension_ui_request` of omp's wire (`.par/ref/omp/src/modes/rpc/wire/frames.ts`, fix187 t3, backlog b772).
//! In `--mode rpc-ui` omp sends the question of its `ask` tool as one of them and WAITS for the answer, so a frame that is not answered holds a turn
//! for ever: every method that waits (`select`, `confirm`, `input`, `editor`, `ask`) is answered, one way or the other, and the answer of an `ask` is
//! what omp's `parseAskDialogResponse` takes (an array of `{id, selectedOptions, customInput?}`, one for each question in order: it throws at anything
//! else, and the tool then fails). The frames are the ones the wire's types say; no real omp is run.

use super::omp_standin::*;
use super::*;
use crate::acp::omp_rpc::{MAX_PENDING_RPC, OmpRpcBridge};

/// One `extension_ui_request` with the fields that its method has, its `id` made of the method's name.
fn ui(method: &str, fields: Value) -> String {
    let mut frame = json!({"type": "extension_ui_request", "id": format!("ui-{method}"), "method": method});
    for (key, value) in fields.as_object().expect("fields are an object") {
        frame[key] = value.clone();
    }
    frame.to_string()
}

/// A question of omp's `ask` tool, as `AskQuestion` says it is: `options` are `{label, description?}`.
fn question(id: &str, text: &str, labels: &[&str], multi: bool) -> Value {
    let options: Vec<Value> = labels.iter().map(|label| json!({"label": label, "description": format!("the {label} way")})).collect();
    json!({"id": id, "question": text, "options": options, "multi": multi})
}

/// A frame of each of the twelve methods of `wire/frames.ts`: the fields its type requires and the ones that a real omp adds.
fn every_method() -> Vec<(&'static str, String)> {
    vec![
        ("select", ui("select", json!({"title": "Pick", "options": ["a", "b"], "timeout": 60000}))),
        ("confirm", ui("confirm", json!({"title": "Sure?", "message": "Delete it"}))),
        ("input", ui("input", json!({"title": "Name", "placeholder": "a name"}))),
        ("editor", ui("editor", json!({"title": "Edit", "prefill": "text", "promptStyle": true}))),
        ("ask", ui("ask", json!({"questions": [question("which", "Which one?", &["x", "y"], false)]}))),
        ("cancel", ui("cancel", json!({"targetId": "ui-select"}))),
        ("notify", ui("notify", json!({"message": "hello", "notifyType": "info"}))),
        ("setStatus", ui("setStatus", json!({"statusKey": "k", "statusText": "busy"}))),
        ("setWidget", ui("setWidget", json!({"widgetKey": "w", "widgetLines": ["one", "two"], "widgetPlacement": "aboveEditor"}))),
        ("setTitle", ui("setTitle", json!({"title": "A title"}))),
        ("set_editor_text", ui("set_editor_text", json!({"text": "typed"}))),
        ("open_url", ui("open_url", json!({"url": "https://example.com/login", "launchUrl": "http://127.0.0.1:9/x", "instructions": "Open it"}))),
    ]
}

const WAITS: [&str; 5] = ["select", "confirm", "input", "editor", "ask"];

/// What an engine answers to the form that was made of each method's frame, when a person fills it in properly.
fn proper_answer(method: &str) -> Value {
    match method {
        "select" => json!({"action": "accept", "content": {"value": "a"}}),
        "confirm" => json!({"action": "accept", "content": {"value": true}}),
        "input" => json!({"action": "accept", "content": {"value": "Bob"}}),
        "editor" => json!({"action": "accept", "content": {"value": "edited"}}),
        _ => json!({"action": "accept", "content": {"which": "y"}}),
    }
}

fn parsed(lines: &[String]) -> Vec<Value> {
    lines.iter().map(|line| serde_json::from_str(line).expect("a line of JSON")).collect()
}

/// The id of the form that the bridge put to the engine, when it did.
fn form_id(told: &[Message]) -> Option<Value> {
    told.iter().find_map(|message| match message {
        Message::Request { id, method, .. } if method == "elicitation/create" => Some(id.clone()),
        _ => None,
    })
}

#[test]
fn each_method_of_the_wire_is_a_card_a_quiet_notice_or_nothing_and_none_sends_a_word_to_omp_by_itself() {
    // method -> (is it a form for the person, how many messages it makes for the engine)
    let table = [
        ("select", (true, 1)),
        ("confirm", (true, 1)),
        ("input", (true, 1)),
        ("editor", (true, 1)),
        ("ask", (true, 1)),
        ("cancel", (false, 0)),
        ("notify", (false, 1)),
        ("setStatus", (false, 1)),
        ("setWidget", (false, 1)),
        ("setTitle", (false, 1)),
        ("set_editor_text", (false, 1)),
        ("open_url", (false, 1)),
    ];
    let frames = every_method();
    assert_eq!(frames.len(), 12, "the wire has twelve methods");
    for (method, frame) in &frames {
        let mut bridge = OmpRpcBridge::new();
        let (to_omp, told) = bridge.from_rpc(frame);
        let (form, count) = table.iter().find(|(name, _)| name == method).map(|(_, row)| *row).expect("a row");
        assert!(to_omp.is_empty(), "{method}: nothing is sent to omp until the person has answered: {to_omp:?}");
        assert_eq!(told.len(), count, "{method}: {told:?}");
        assert_eq!(form_id(&told).is_some(), form, "{method}: a form is made for exactly the methods that wait");
        assert_eq!(WAITS.contains(method), form, "{method}");
    }
}

#[test]
fn a_form_is_answered_once_by_the_id_of_its_request_whatever_the_engine_says() {
    for method in WAITS {
        let frame = every_method().into_iter().find(|(name, _)| *name == method).unwrap().1;
        let answers: [(&str, Result<Value, &str>); 6] = [
            ("a proper answer", Ok(proper_answer(method))),
            ("an accept that has nothing in it", Ok(json!({"action": "accept", "content": {}}))),
            ("an accept that has no content", Ok(json!({"action": "accept"}))),
            ("a cancel", Ok(json!({"action": "cancel"}))),
            ("a decline", Ok(json!({"action": "decline"}))),
            ("an error", Err("boom")),
        ];
        for (what, result) in answers {
            let mut bridge = OmpRpcBridge::new();
            let (_, told) = bridge.from_rpc(&frame);
            let id = form_id(&told).expect("a form");
            let line = match result {
                Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string(),
                Err(message) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": message}}).to_string(),
            };
            let (to_omp, _) = bridge.from_engine(&line);
            let sent = parsed(&to_omp);
            assert_eq!(sent.len(), 1, "{method}, {what}: exactly one answer reaches omp: {to_omp:?}");
            assert_eq!((sent[0]["type"].as_str(), sent[0]["id"].as_str()), (Some("extension_ui_response"), Some(format!("ui-{method}").as_str())), "{method}, {what}");
            // The same answer a second time is nothing: omp was answered.
            assert!(bridge.from_engine(&line).0.is_empty(), "{method}, {what}: the form is answered once");
            if what == "a proper answer" {
                let key = match method {
                    "select" | "input" | "editor" => "value",
                    "confirm" => "confirmed",
                    _ => "answers",
                };
                assert!(sent[0].get(key).is_some() && sent[0].get("cancelled").is_none(), "{method}: {sent:?}");
            } else if ["a cancel", "a decline", "an error"].contains(&what) {
                // What is not an answer is the dismissal that omp knows: `cancelled`.
                assert_eq!(sent[0]["cancelled"], json!(true), "{method}, {what}: {sent:?}");
            }
        }
    }
}

#[test]
fn a_form_that_cannot_be_shown_is_cancelled_at_once() {
    for (what, frame) in [
        ("a select with no option", ui("select", json!({"title": "Pick", "options": []}))),
        ("an ask with no question", ui("ask", json!({"questions": []}))),
    ] {
        let mut bridge = OmpRpcBridge::new();
        let (to_omp, told) = bridge.from_rpc(&frame);
        let sent = parsed(&to_omp);
        assert!(told.is_empty(), "{what}: nothing is shown: {told:?}");
        assert_eq!(sent.len(), 1, "{what}: {to_omp:?}");
        assert_eq!((sent[0]["type"].as_str(), sent[0]["cancelled"].clone()), (Some("extension_ui_response"), json!(true)), "{what}");
    }
}

#[test]
fn a_form_that_is_pushed_out_by_too_many_is_cancelled_and_not_left_to_wait() {
    let mut bridge = OmpRpcBridge::new();
    let mut cancelled = Vec::new();
    for n in 0..MAX_PENDING_RPC + 3 {
        let frame = json!({"type": "extension_ui_request", "id": format!("many-{n:04}"), "method": "confirm", "title": "Sure?"}).to_string();
        let (to_omp, _) = bridge.from_rpc(&frame);
        cancelled.extend(parsed(&to_omp).into_iter().map(|sent| (sent["id"].as_str().unwrap_or_default().to_string(), sent["cancelled"].clone())));
    }
    // The oldest are the ones that go, one for each that came over the number, and omp is told each is not answered.
    let ids: Vec<&str> = cancelled.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["many-0000", "many-0001", "many-0002"], "{cancelled:?}");
    assert!(cancelled.iter().all(|(_, cancelled)| *cancelled == json!(true)));
}

// ---- the answer of an ask

/// What omp's `parseAskDialogResponse` does with an answer, as `rpc-mode.ts` says (`.par/ref/omp/src/modes/rpc/rpc-mode.ts`, 936 to 996): it takes
/// an array with one answer for each question in order, each with the question's own id, `selectedOptions` that are labels of that question and not
/// twice, a `customInput` that is text, and for a question of one choice not more than one answer in all. Anything else it throws at.
fn omp_takes(questions: &[Value], response: &Value) -> Result<(), String> {
    let Some(answers) = response.get("answers").and_then(Value::as_array).filter(|answers| answers.len() == questions.len()) else {
        return Err(format!("Ask dialog response must carry {} answers in question order", questions.len()));
    };
    for (index, question) in questions.iter().enumerate() {
        let answer = &answers[index];
        if answer.get("id") != question.get("id") {
            return Err(format!("Ask dialog answer {index} must have id {}", question["id"]));
        }
        let labels: Vec<&str> = question["options"].as_array().into_iter().flatten().filter_map(|option| option["label"].as_str()).collect();
        let Some(selected) = answer.get("selectedOptions").and_then(Value::as_array) else {
            return Err(format!("answer {index} must carry a selectedOptions array"));
        };
        let mut seen = Vec::new();
        for label in selected {
            let label = label.as_str().filter(|label| labels.contains(label)).ok_or_else(|| format!("answer {index} selected an unknown option {label}"))?;
            if seen.contains(&label) {
                return Err(format!("answer {index} selected {label} twice"));
            }
            seen.push(label);
        }
        let custom = match answer.get("customInput") {
            None | Some(Value::Null) => None,
            Some(Value::String(text)) => Some(text.trim()).filter(|text| !text.is_empty()),
            Some(_) => return Err(format!("answer {index} customInput must be a string")),
        };
        let multi = question["multi"].as_bool().unwrap_or(false);
        if !multi && (selected.len() > 1 || (!selected.is_empty() && custom.is_some())) {
            return Err(format!("answer {index} is single-select but carries more than one answer"));
        }
    }
    Ok(())
}

/// A bridge that was asked `questions`, and the line that reaches omp when the engine answers the form with `content`.
fn answered(questions: &[Value], content: Value) -> Value {
    let mut bridge = OmpRpcBridge::new();
    let (_, told) = bridge.from_rpc(&ui("ask", json!({"questions": questions})));
    let id = form_id(&told).expect("a form");
    let line = json!({"jsonrpc": "2.0", "id": id, "result": {"action": "accept", "content": content}}).to_string();
    let (to_omp, _) = bridge.from_engine(&line);
    assert_eq!(to_omp.len(), 1, "{to_omp:?}");
    serde_json::from_str(&to_omp[0]).unwrap()
}

#[test]
fn the_answer_of_an_ask_is_the_array_that_omp_takes_with_the_labels_of_what_was_chosen() {
    let target = question("target", "Which target?", &["release", "debug"], false);
    let features = question("features", "Which features?", &["gui", "offscreen"], true);
    let note = json!({"id": "note", "question": "Anything else?", "options": []});

    // One question of one choice: the key of the form is the question's own id.
    let one = [target.clone()];
    let sent = answered(&one, json!({"target": "debug"}));
    assert_eq!(sent["answers"], json!([{"id": "target", "selectedOptions": ["debug"]}]));
    omp_takes(&one, &sent).unwrap();
    // The person's own words take the place of the choice: omp throws at a single choice that carries both.
    let sent = answered(&one, json!({"target__other": "  nightly  "}));
    assert_eq!(sent["answers"], json!([{"id": "target", "selectedOptions": [], "customInput": "nightly"}]));
    omp_takes(&one, &sent).unwrap();
    let sent = answered(&one, json!({"target": "release", "target__other": "nightly"}));
    assert_eq!(sent["answers"], json!([{"id": "target", "selectedOptions": [], "customInput": "nightly"}]));
    omp_takes(&one, &sent).unwrap();
    // Nothing chosen is an answer with no choice, and blank words are none.
    let sent = answered(&one, json!({"target__other": "   "}));
    assert_eq!(sent["answers"], json!([{"id": "target", "selectedOptions": []}]));
    omp_takes(&one, &sent).unwrap();

    // Several questions: the keys are `q0`, `q1`, and the answers go in the order of the questions, with a list for the one that takes several.
    let two = [target.clone(), features.clone()];
    let sent = answered(&two, json!({"q0": "release", "q1": ["offscreen", "gui"], "q1__other": "docs"}));
    assert_eq!(
        sent["answers"],
        json!([{"id": "target", "selectedOptions": ["release"]}, {"id": "features", "selectedOptions": ["offscreen", "gui"], "customInput": "docs"}])
    );
    omp_takes(&two, &sent).unwrap();
    // A label that the question does not have, and one that comes twice, are left out and not sent for omp to throw at.
    let sent = answered(&two, json!({"q0": "release", "q1": ["gui", "gui", "zzz"]}));
    assert_eq!(sent["answers"][1], json!({"id": "features", "selectedOptions": ["gui"]}));
    omp_takes(&two, &sent).unwrap();

    // A question that has no choice to make is answered by words, which the form keeps under the question's own key.
    let free = [note.clone()];
    let sent = answered(&free, json!({"note": "ship it"}));
    assert_eq!(sent["answers"], json!([{"id": "note", "selectedOptions": [], "customInput": "ship it"}]));
    omp_takes(&free, &sent).unwrap();

    // What the form says that is not an acceptance is the dismissal.
    let mut bridge = OmpRpcBridge::new();
    let (_, told) = bridge.from_rpc(&ui("ask", json!({"questions": [target]})));
    let line = json!({"jsonrpc": "2.0", "id": form_id(&told).unwrap(), "result": {"action": "cancel"}}).to_string();
    let sent: Value = serde_json::from_str(&bridge.from_engine(&line).0[0]).unwrap();
    assert_eq!((sent["cancelled"].clone(), sent.get("answers")), (json!(true), None));
}

// ---- through the engine

#[test]
fn a_question_that_omp_asks_is_a_card_in_the_thread_and_the_choice_reaches_omp_as_answers_with_the_label() {
    let folder = work_folder("omp-rpc-ui-ask");
    let mut wired = Wired::start(omp_rpc_options(&folder, None), Vec::new());
    wired.heard();
    // omp in `rpc-ui`, told `set_ask_dialog`, asks in a turn.
    let (to_omp, told) = wired.bridge.from_rpc(&ui("ask", json!({"questions": [question("target", "Which target?", &["release", "debug"], false)]})));
    assert!(to_omp.is_empty());
    for message in told {
        wired.talk.ev(Ev::Agent(message));
    }
    let told = wired.heard();
    let Some(chat::Event::Ask { id, what, title, offers, shape, .. }) = told.iter().rev().find(|event| matches!(event, chat::Event::Ask { .. })) else {
        panic!("a question in {told:?}");
    };
    assert_eq!((*what, title.as_str()), (chat::AskKind::Question, "Which target?"));
    assert_eq!(offers, &["release", "debug"]);
    assert!(shape.free.is_some(), "the row for the person's own words is there: {shape:?}");
    let asked = *id;
    wired.talk.says(chat::Input::Answer { ask: asked, choice: Some(1) });
    wired.run();
    let reply = wired.omp.got.iter().find(|frame| frame["type"] == "extension_ui_response").expect("omp was answered");
    assert_eq!(reply["id"], "ui-ask");
    assert_eq!(reply["answers"], json!([{"id": "target", "selectedOptions": ["debug"]}]));
    omp_takes(&[question("target", "Which target?", &["release", "debug"], false)], reply).unwrap();
    // Words of the person's own go as the custom input of the question, and no choice with them.
    let (_, told) = wired.bridge.from_rpc(&ui("ask", json!({"questions": [question("target", "Which target?", &["release", "debug"], false)]})));
    for message in told {
        wired.talk.ev(Ev::Agent(message));
    }
    let told = wired.heard();
    let Some(chat::Event::Ask { id, .. }) = told.iter().rev().find(|event| matches!(event, chat::Event::Ask { .. })) else {
        panic!("a second question in {told:?}");
    };
    let second = *id;
    wired.omp.got.clear();
    wired.talk.says(chat::Input::Reply { ask: second, text: "nightly".into() });
    wired.run();
    let reply = wired.omp.got.iter().find(|frame| frame["type"] == "extension_ui_response").expect("omp was answered again");
    assert_eq!(reply["answers"], json!([{"id": "target", "selectedOptions": [], "customInput": "nightly"}]));
}
