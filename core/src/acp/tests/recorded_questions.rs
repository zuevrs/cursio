//! The questions that Devin, OpenCode and Droid asked in the runs that were recorded of them (`captures/devin-*-question*.jsonl`, `captures/opencode-*-question*.jsonl`,
//! `captures/droid-1.25.0-ask-user-and-read.jsonl`): the form that each sent by `elicitation/create` is put to a Thread of that agent as it came, the Thread shows it as the card of a question with
//! the choices that the agent gave, and what was recorded is answered. What goes back to the agent is what the recording says went back to it. No agent runs: only what each of them said is replayed.

use super::dialect_helpers::thread_of;
use super::*;
use crate::vendors::VendorId;

/// The agent that asked in each recording, and the recording.
const ASKED: [(VendorId, &str); 5] = [
    (VendorId::Devin, "devin-2026-12-11-question"),
    (VendorId::Devin, "devin-2026-12-11-question-8759"),
    (VendorId::OpenCode, "opencode-2026-12-11-question"),
    (VendorId::OpenCode, "opencode-2026-12-11-question-36d0"),
    (VendorId::OpenCode, "opencode-2026-12-11-question-ebd1"),
];

/// What a recording holds of the question: the parameters of the form that the agent sent, and the result that the Thread sent back to it.
fn recorded(name: &str) -> (Value, Value) {
    let file = crate::testkit::tree::root().join(format!("core/src/acp/tests/captures/{name}.jsonl"));
    let text = std::fs::read_to_string(&file).unwrap_or_else(|why| panic!("{name}: {why}"));
    // Each line says which way it went (`<` is what the agent sent, `>` what the Thread sent) and holds the line itself.
    let lines: Vec<(String, Value)> = text
        .lines()
        .filter_map(|line| {
            let wrapped: Value = serde_json::from_str(line).ok()?;
            let sent: Value = serde_json::from_str(wrapped["line"].as_str()?).ok()?;
            Some((wrapped["d"].as_str()?.to_string(), sent))
        })
        .collect();
    let (id, params) = lines
        .iter()
        .find(|(way, sent)| way == "<" && sent["method"] == "elicitation/create")
        .map(|(_, sent)| (sent["id"].clone(), sent["params"].clone()))
        .unwrap_or_else(|| panic!("{name}: the agent asks no form"));
    let answer = lines
        .iter()
        .find(|(way, sent)| way == ">" && sent["id"] == id && sent.get("result").is_some())
        .map(|(_, sent)| sent["result"].clone())
        .unwrap_or_else(|| panic!("{name}: the Thread answers no form"));
    (params, answer)
}

#[test]
fn every_recorded_question_of_devin_and_opencode_is_shown_with_its_choices_and_answered_as_it_was() {
    for (vendor, name) in ASKED {
        let (mut params, answered) = recorded(name);
        let choices: Vec<String> = params["requestedSchema"]["properties"]["q0"]["oneOf"]
            .as_array()
            .unwrap_or_else(|| panic!("{name}: the form offers a choice"))
            .iter()
            .filter_map(|choice| choice["title"].as_str().map(str::to_string))
            .collect();
        let picked = answered["content"]["q0"].as_str().unwrap_or_else(|| panic!("{name}: a choice was answered: {answered}"));
        let at = choices.iter().position(|title| title == picked).unwrap_or_else(|| panic!("{name}: {picked} is none of {choices:?}"));
        let mut talk = Talk::new(Options { prompt: Some("ask me".into()), ..thread_of(vendor) });
        talk.up();
        talk.heard();
        // The recording names its session by a stand-in word; the Thread's is `s1`.
        params["sessionId"] = json!("s1");
        talk.hears(json!({"jsonrpc": "2.0", "id": 9100, "method": "elicitation/create", "params": params}));
        let told = talk.heard();
        let (ask, kind, _, offers) = ask_of(&told);
        assert_eq!(kind, chat::AskKind::Question, "{name}");
        assert_eq!(offers, choices, "{name}: the choices that the agent gave are the ones that the Thread shows");
        talk.says(chat::Input::Answer { ask, choice: Some(at) });
        let reply = talk.sent.last().expect("the Thread answered");
        assert_eq!(reply["id"], 9100, "{name}: {reply}");
        assert_eq!(reply["result"], answered, "{name}: what goes back to the agent is what the recording says went back");
    }
}

#[test]
fn the_recorded_question_of_droid_is_asked_the_choice_first_and_the_line_beside_it_next_and_answered_as_it_was() {
    let name = "droid-1.25.0-ask-user-and-read";
    let (mut params, answered) = recorded(name);
    // Droid asks with a choice and, beside it, a line for the answer that is none of the choices. It names the line `question_1_other`, with one underscore, which is no companion that the
    // Thread pairs with a choice (`__other`, `_custom`, `_note`): the line is a field of its own, asked after the choice, and nothing goes back to the agent until both are given.
    let rows = params["requestedSchema"]["properties"]["question_1"]["oneOf"].as_array().unwrap_or_else(|| panic!("{name}: the form offers a choice"));
    let titles: Vec<String> = rows.iter().filter_map(|row| row["title"].as_str().map(str::to_string)).collect();
    let picked = &answered["content"]["question_1"];
    let at = rows.iter().position(|row| row["const"] == *picked).unwrap_or_else(|| panic!("{name}: {picked} is none of the choices"));
    let written = answered["content"]["question_1_other"].as_str().unwrap_or_else(|| panic!("{name}: a line was written beside the choice: {answered}")).to_string();
    let mut talk = Talk::new(Options { prompt: Some("ask me".into()), ..thread_of(VendorId::Droid) });
    talk.up();
    talk.heard();
    params["sessionId"] = json!("s1");
    talk.hears(json!({"jsonrpc": "2.0", "id": 9100, "method": "elicitation/create", "params": params}));
    let (ask, kind, _, offers) = ask_of(&talk.heard());
    assert_eq!(kind, chat::AskKind::Question, "{name}");
    assert_eq!(offers, titles, "{name}: the choices that the agent gave are the ones that the Thread shows");
    talk.says(chat::Input::Answer { ask, choice: Some(at) });
    assert!(talk.sent.iter().all(|sent| sent["id"] != 9100), "{name}: the choice alone is not the answer: {:?}", talk.sent_methods());
    let (ask, kind, _, _) = ask_of(&talk.heard());
    assert_eq!(kind, chat::AskKind::Question, "{name}: the line beside the choice is asked next");
    talk.says(chat::Input::Reply { ask, text: written });
    let reply = talk.sent.last().expect("the Thread answered");
    assert_eq!(reply["id"], 9100, "{name}: {reply}");
    assert_eq!(reply["result"], answered, "{name}: what goes back to the agent is what the recording says went back");
}
