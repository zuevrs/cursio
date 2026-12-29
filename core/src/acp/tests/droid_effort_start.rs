//! A start of Droid at a model and a level of effort, served by a peer that has the shape of its recorded session (`src/vendors/traces/droid/droid_read.jsonl`, Droid 1.25.0).
//!
//! `effort_after_model.rs` pins what the engine does with lists that are typed there by hand. Here the lists are those of the recording: the answer to `session/new` as Droid gives it (its `models` and
//! `modes`, the `_meta.factory` levels of each model, the options `autonomy_level`, `model` and `reasoning_effort`), with the models made into A, which has the levels `low` and `high`, and B, which has
//! `max` besides. The profile `--model B --effort max` is asked of the session that is in A, and what an old word does to that start is tried.
//!
//! No Droid runs: the peer is typed here. What it says of a settings call follows the one exchange that is recorded (`captures/droid-2026-12-10-history.jsonl`: the update with the whole list comes before
//! the answer, and the answer carries the same list), and it takes the calls in the order they came, one after the other, as Droid's own program does. A model that is the model already changes nothing.
//! The recording has no answer to a change of the model or of a level, so the list that the peer says after one is its own: the levels of the model it is in, and the level that was asked last. What a real
//! server does with a first message that follows a settings call is not shown here, only what is sent to it and in which order.

use super::dialect_helpers::thread_of;
use super::effort_after_model::{A, B, answer, ask, asked, chip, levels, notes, profile_b_at_max, refuse};
use super::*;
use crate::vendors::VendorId;

/// The levels that each model lists (`_meta.factory.supportedReasoningEfforts` of the models in the recording).
const LEVELS_OF_A: &[&str] = &["low", "high"];
const LEVELS_OF_B: &[&str] = &["low", "high", "max"];
const LEVELS_OF_B_WITHOUT_MAX: &[&str] = &["low", "high"];

/// The level that each model begins at (`defaultReasoningEffort` in the recording).
const BEGINS_AT: &str = "high";

/// The answer to `initialize` (`0`) or to `session/new` (`1`) that the recording has.
fn recorded(line: usize) -> Value {
    let text = include_str!("../../vendors/traces/droid/droid_read.jsonl").lines().nth(line).expect("a line of the recording");
    serde_json::from_str::<Value>(text).expect("a line of JSON")["result"].clone()
}

fn factory(levels: &[&str]) -> Value {
    json!({"factory": {"supportedReasoningEfforts": levels, "defaultReasoningEffort": BEGINS_AT}})
}

fn title(level: &str) -> String {
    let mut letters = level.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect::<String>()).unwrap_or_default()
}

fn option_of<'a>(options: &'a mut [Value], id: &str) -> &'a mut Value {
    options.iter_mut().find(|option| option["id"] == id).unwrap_or_else(|| panic!("the recording has the option {id}"))
}

/// The frame in which Droid says the whole list of options of the session.
fn update_of(options: &[Value]) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": {"sessionUpdate": "config_option_update", "configOptions": options}}})
}

/// What the peer sends for one settings call: the update that carries the whole list, where something changed, and then the answer.
struct Frames {
    update: Option<Value>,
    answer: Value,
}

/// The peer: Droid's end of a session as far as the model and the level go.
struct Droid {
    model: String,
    effort: String,
    /// Whether B lists no `max`, for a start that asks a level that the model it changes to does not have.
    b_lacks_max: bool,
    /// How many of the settings calls that were sent the peer has taken.
    served: usize,
}

impl Droid {
    fn in_model(model: &str, effort: &str) -> Droid {
        Droid { model: model.into(), effort: effort.into(), b_lacks_max: false, served: 0 }
    }

    fn without_max_in_b(mut self) -> Droid {
        self.b_lacks_max = true;
        self
    }

    fn levels_of(&self, model: &str) -> &'static [&'static str] {
        match (model == B, self.b_lacks_max) {
            (false, _) => LEVELS_OF_A,
            (true, false) => LEVELS_OF_B,
            (true, true) => LEVELS_OF_B_WITHOUT_MAX,
        }
    }

    /// The options of the session, as the recording has them, with the model and the level as the peer has them now.
    fn options(&self) -> Vec<Value> {
        let mut options = recorded(1)["configOptions"].as_array().expect("the options of the session").clone();
        let model = option_of(&mut options, "model");
        model["currentValue"] = json!(self.model);
        model["options"] = json!([
            {"value": A, "name": "Model A", "_meta": factory(self.levels_of(A))},
            {"value": B, "name": "Model B", "_meta": factory(self.levels_of(B))},
        ]);
        let effort = option_of(&mut options, "reasoning_effort");
        effort["currentValue"] = json!(self.effort);
        effort["options"] = json!(self.levels_of(&self.model).iter().map(|level| json!({"value": level, "name": title(level)})).collect::<Vec<_>>());
        options
    }

    /// The answer to `session/new`: the recording's, with its models and its options made into the peer's.
    fn session(&self) -> Value {
        let mut result = recorded(1);
        result["sessionId"] = json!("s1");
        result["models"]["currentModelId"] = json!(self.model);
        result["models"]["availableModels"] = json!([
            {"modelId": A, "name": "Model A", "supportedReasoningEfforts": self.levels_of(A), "_meta": factory(self.levels_of(A))},
            {"modelId": B, "name": "Model B", "supportedReasoningEfforts": self.levels_of(B), "_meta": factory(self.levels_of(B))},
        ]);
        result["configOptions"] = json!(self.options());
        result
    }

    /// The peer takes the next settings call that it has not taken, and sends back what it sends for it. A model or a level that it does not list is refused.
    fn takes(&mut self, talk: &Talk) -> Frames {
        let call = talk.sent.iter().filter(|sent| sent["method"] == "session/set_config_option").nth(self.served).expect("a settings call that the peer has not taken");
        self.served += 1;
        let id = call["id"].clone();
        let (config, value) = (call["params"]["configId"].as_str().unwrap_or_default(), call["params"]["value"].as_str().unwrap_or_default());
        let listed = match config {
            "model" => value == A || value == B,
            "reasoning_effort" => self.levels_of(&self.model).contains(&value),
            _ => false,
        };
        if !listed {
            return Frames { update: None, answer: json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32602, "message": "Invalid params"}}) };
        }
        let before = self.options();
        match config {
            "model" => self.model = value.to_string(),
            _ => self.effort = value.to_string(),
        }
        let options = self.options();
        let update = (options != before).then(|| update_of(&options));
        Frames { update, answer: json!({"jsonrpc": "2.0", "id": id, "result": {"configOptions": options}}) }
    }
}

/// The peer takes the next settings call and answers it, the update first.
fn serve(talk: &mut Talk, droid: &mut Droid) {
    let frames = droid.takes(talk);
    if let Some(update) = frames.update {
        talk.hears(update);
    }
    talk.hears(frames.answer);
}

/// A Thread of Droid that a profile begins, with a first message: the handshake is the recording's and the session is the peer's.
fn begun(droid: &Droid) -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("first".into()), ..thread_of(VendorId::Droid) });
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize");
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": recorded(0)}));
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": droid.session()}));
    talk
}

/// The profile `--model B --effort max`, begun against `droid`.
fn start(droid: &Droid) -> Talk {
    profile_b_at_max();
    begun(droid)
}

/// The settings calls and the first message that were sent, in the order they went.
fn order(talk: &Talk) -> Vec<String> {
    talk.sent_methods().into_iter().filter(|method| method == "session/set_config_option" || method == "session/prompt").collect()
}

/// The number of the request that asked for the option `config`.
fn call_of(talk: &Talk, config: &str) -> u64 {
    talk.sent.iter().find(|sent| sent["params"]["configId"] == config).and_then(|sent| sent["id"].as_u64()).expect("a request for that option")
}

/// The level that each list of options that the Thread was told said, in the order they came.
fn efforts_shown(talk: &Talk) -> Vec<String> {
    talk.chat
        .iter()
        .filter_map(|event| match event {
            chat::Event::Settings { items } => items.iter().find(|item| item.id == "reasoning_effort").map(|item| item.current.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_start_at_model_b_and_level_max_asks_the_options_by_their_ids_in_order_before_the_first_message() {
    let mut droid = Droid::in_model(A, "high");
    let mut talk = start(&droid);
    // The session is in A, whose levels are `low` and `high`: the model is asked of the option `model`, nothing else is asked yet, and the first message waits.
    assert_eq!(asked(&talk), [ask("model", B)], "{:?}", talk.sent);
    let model = talk.sent.iter().find(|sent| sent["params"]["configId"] == "model").expect("the model was asked");
    assert_eq!(model["params"], json!({"sessionId": "s1", "configId": "model", "value": B}));
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent);
    assert_eq!(levels(&talk), ["low", "high"]);
    // Droid takes the model: the update and the answer carry the whole list of B, which has `max`. The level is asked of the option `reasoning_effort`, and the first message goes after it.
    serve(&mut talk, &mut droid);
    assert_eq!(levels(&talk), ["low", "high", "max"], "the answer to the model brought the levels of B");
    assert_eq!(asked(&talk), [ask("model", B), ask("reasoning_effort", "max")], "{:?}", talk.sent);
    let level = talk.sent.iter().find(|sent| sent["params"]["configId"] == "reasoning_effort").expect("the level was asked");
    assert_eq!(level["params"], json!({"sessionId": "s1", "configId": "reasoning_effort", "value": "max"}));
    assert_eq!(order(&talk), ["session/set_config_option", "session/set_config_option", "session/prompt"]);
    assert_eq!(prompts_sent(&talk), ["first"]);
    // Droid takes the level: the chips say B at `max`, and the levels are B's.
    serve(&mut talk, &mut droid);
    assert_eq!((chip(&talk, "model"), chip(&talk, "reasoning_effort")), (B.to_string(), "max".to_string()));
    assert_eq!(levels(&talk), ["low", "high", "max"]);
    assert_eq!(prompts_sent(&talk), ["first"], "the first message went once");
    assert!(notes(&talk, false, "`max`").is_empty() && notes(&talk, true, "did not change").is_empty(), "{:?}", talk.chat);
    assert_eq!(talk.exit, None);
}

#[test]
fn a_level_that_the_model_it_began_in_lists_too_is_asked_at_once_behind_the_model() {
    super::super::options::remember_parsed_model(Some(B.into()));
    super::super::options::remember_parsed_choices(Some("low".into()), None);
    let mut droid = Droid::in_model(A, "high");
    let mut talk = begun(&droid);
    // Nothing waits: A lists `low`, so the level goes with the model and the first message after both, as it does for a level that every model has.
    assert_eq!(asked(&talk), [ask("model", B), ask("reasoning_effort", "low")], "{:?}", talk.sent);
    assert_eq!(order(&talk), ["session/set_config_option", "session/set_config_option", "session/prompt"]);
    serve(&mut talk, &mut droid);
    serve(&mut talk, &mut droid);
    assert_eq!((chip(&talk, "model"), chip(&talk, "reasoning_effort")), (B.to_string(), "low".to_string()));
    assert_eq!(levels(&talk), ["low", "high", "max"]);
    assert_eq!(prompts_sent(&talk), ["first"]);
}

#[test]
fn an_update_that_still_lists_the_model_it_began_in_neither_moves_the_chips_back_nor_lets_the_level_go() {
    let mut droid = Droid::in_model(A, "high");
    let older = droid.options();
    let mut talk = start(&droid);
    // Droid says again what it said when the session was made, after the model was asked for and before it took the change.
    talk.hears(update_of(&older));
    assert_eq!((chip(&talk, "model"), chip(&talk, "reasoning_effort")), (B.to_string(), "high".to_string()), "the model that was asked for is not undone by an old word");
    assert_eq!(levels(&talk), ["low", "high"], "the levels are those of the list that was said last");
    assert_eq!(asked(&talk), [ask("model", B)], "{:?}", talk.sent);
    assert!(prompts_sent(&talk).is_empty(), "an old word does not let go of what waits for the model's answer: {:?}", talk.sent);
    // Then it takes the change, in its own order.
    serve(&mut talk, &mut droid);
    assert_eq!(asked(&talk), [ask("model", B), ask("reasoning_effort", "max")], "{:?}", talk.sent);
    assert_eq!(prompts_sent(&talk), ["first"]);
    serve(&mut talk, &mut droid);
    assert_eq!((chip(&talk, "model"), chip(&talk, "reasoning_effort")), (B.to_string(), "max".to_string()));
    assert_eq!(levels(&talk), ["low", "high", "max"]);
}

#[test]
fn an_old_update_that_comes_after_the_level_was_asked_does_not_take_the_level_back_before_droid_answers_it() {
    let mut droid = Droid::in_model(A, "high");
    let older = droid.options();
    let mut talk = start(&droid);
    serve(&mut talk, &mut droid);
    assert_eq!(asked(&talk), [ask("model", B), ask("reasoning_effort", "max")], "{:?}", talk.sent);
    talk.hears(update_of(&older));
    assert_eq!(chip(&talk, "reasoning_effort"), "max", "the level that was asked is what the Thread has until the agent answers it, whatever an old list says");
    assert_eq!(asked(&talk).len(), 2, "the old list asks nothing: {:?}", talk.sent);
    serve(&mut talk, &mut droid);
    assert_eq!((chip(&talk, "model"), chip(&talk, "reasoning_effort")), (B.to_string(), "max".to_string()));
    assert_eq!(levels(&talk), ["low", "high", "max"]);
    let shown = efforts_shown(&talk);
    let asked_at = shown.iter().position(|level| level == "max").expect("the level was shown once it was asked");
    assert!(shown[asked_at..].iter().all(|level| level == "max"), "no list after the ask says another level: {shown:?}");
}

#[test]
fn a_level_that_the_new_model_does_not_list_is_not_asked_and_is_never_shown_as_applied() {
    let mut droid = Droid::in_model(A, "high").without_max_in_b();
    let mut talk = start(&droid);
    serve(&mut talk, &mut droid);
    assert_eq!(asked(&talk), [ask("model", B)], "a level that the list of B does not hold is not asked: {:?}", talk.sent);
    assert_eq!(prompts_sent(&talk), ["first"], "what waited goes once the answer is in");
    let said = notes(&talk, false, "`max`");
    let [text] = &said[..] else { panic!("one quiet line and no more: {:?}", talk.chat) };
    assert!(text.contains("Droid") && text.contains("low, high"), "it names the agent and the levels that B has: {text}");
    assert_eq!((chip(&talk, "model"), chip(&talk, "reasoning_effort")), (B.to_string(), "high".to_string()));
    assert_eq!(levels(&talk), ["low", "high"]);
    assert!(efforts_shown(&talk).iter().all(|level| level != "max"), "no list said `max`: {:?}", efforts_shown(&talk));
    assert_eq!(talk.exit, None);
}

#[test]
fn a_level_that_droid_takes_but_runs_as_another_is_shown_as_the_level_it_runs() {
    let mut droid = Droid::in_model(A, "high");
    let mut talk = start(&droid);
    serve(&mut talk, &mut droid);
    // Droid answers the call for `max` with the list as it is: the call was taken, and the model runs at `high`.
    let effort_call = call_of(&talk, "reasoning_effort");
    answer(&mut talk, effort_call, droid.options());
    assert_eq!(chip(&talk, "reasoning_effort"), "high", "the chip says the level that the agent says it runs, not the one that was asked");
    assert_eq!(chip(&talk, "model"), B);
    assert_eq!(levels(&talk), ["low", "high", "max"]);
    assert_eq!(prompts_sent(&talk), ["first"]);
}

#[test]
fn a_model_that_droid_refuses_leaves_both_chips_on_what_it_holds_and_asks_no_level() {
    let droid = Droid::in_model(A, "high");
    let mut talk = start(&droid);
    let model_call = call_of(&talk, "model");
    refuse(&mut talk, model_call);
    assert_eq!(asked(&talk), [ask("model", B)], "a level of a model that was refused is not asked: {:?}", talk.sent);
    assert_eq!((chip(&talk, "model"), chip(&talk, "reasoning_effort")), (A.to_string(), "high".to_string()));
    assert_eq!(levels(&talk), ["low", "high"]);
    assert_eq!(notes(&talk, true, "did not change").len(), 1, "the refusal is said once, red: {:?}", talk.chat);
    assert_eq!(notes(&talk, false, "`max`").len(), 1, "and the level that was left out is said once, quiet: {:?}", talk.chat);
    assert!(efforts_shown(&talk).iter().all(|level| level != "max"), "no list said `max`: {:?}", efforts_shown(&talk));
    assert_eq!(prompts_sent(&talk), ["first"], "the first message goes on the model that the agent holds");
}

#[test]
fn a_level_that_droid_refuses_is_said_in_red_and_the_chip_is_left_on_the_level_the_model_holds() {
    let mut droid = Droid::in_model(A, "high");
    let mut talk = start(&droid);
    serve(&mut talk, &mut droid);
    let effort_call = call_of(&talk, "reasoning_effort");
    refuse(&mut talk, effort_call);
    assert_eq!((chip(&talk, "model"), chip(&talk, "reasoning_effort")), (B.to_string(), "high".to_string()));
    assert_eq!(levels(&talk), ["low", "high", "max"]);
    assert_eq!(notes(&talk, true, "did not change").len(), 1, "the refusal is said once, red: {:?}", talk.chat);
    let shown = efforts_shown(&talk);
    assert_eq!(shown.last().map(String::as_str), Some("high"), "{shown:?}");
    assert_eq!(prompts_sent(&talk), ["first"], "the first message went, once");
}
