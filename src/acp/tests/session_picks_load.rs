//! A session that is loaded is shown at what the agent says it stands at: the mode, the model and the level that the person left it on in the agent's own
//! screen, and not what a Thread that began new says, nor what the pane's last Thread had. The agent here is a stand-in with OpenCode's own options
//! (`chat_options::fixtures::opencode`): `session/new` says one set of values and `session/load` of the session that was worked in on the screen says
//! another, and the Thread's chips follow the second. The engine asks the agent for nothing of its own: what the window carries over a switch is
//! the window's to ask (`workspace::fork_carry`), once the agent is ready.

use super::*;
use crate::chat_options::{self, fixtures};

const SONNET: &str = "anthropic/claude-sonnet-4-5";
const GPT: &str = "openai/gpt-5.2";

/// OpenCode's options for a session that stands at `mode`, `model` and `effort`.
fn opencode_at(mode: &str, model: &str, effort: &str) -> Value {
    let mut answer = fixtures::opencode();
    for (id, value) in [("mode", mode), ("model", model), ("effort", effort)] {
        let options = answer["configOptions"].as_array_mut().expect("the options");
        let option = options.iter_mut().find(|option| option["id"] == id).expect("an option of OpenCode");
        option["currentValue"] = json!(value);
    }
    answer
}

/// The answer to `session/load`: the options of the session as it stands, and no session id (the session is the one that was asked for).
fn loaded_at(mode: &str, model: &str, effort: &str) -> Value {
    let mut answer = opencode_at(mode, model, effort);
    answer.as_object_mut().expect("an answer").remove("sessionId");
    answer
}

/// What the Thread is at: the mode, the model and the level, by the options' ids.
fn standing(items: &[chat::Setting]) -> [String; 3] {
    let at = |id: &str| items.iter().find(|item| item.id == id).map(|item| item.current.clone()).unwrap_or_default();
    [at("mode"), at("model"), at("effort")]
}

#[test]
fn a_thread_that_loads_a_session_has_the_picks_that_the_agent_says_the_session_has_and_not_those_of_a_new_one() {
    // A Thread that begins new is at what the agent starts at.
    let mut fresh = Talk::new(chatty());
    fresh.up_saying(opencode_at("build", SONNET, "default"));
    assert_eq!(standing(&settings_told(&fresh.heard())), ["build", SONNET, "default"]);
    // The same agent loads the session that was worked in on its own screen (the plan agent, the other model, the highest level): the chips are those.
    let mut talk = Talk::new(Options { resume: Some("ses_screen".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    assert_eq!(talk.sent[1]["method"], "session/load");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": loaded_at("plan", GPT, "max")}));
    let told = talk.heard();
    assert_eq!(standing(&settings_told(&told)), ["plan", GPT, "max"], "what the loaded session says, not what a new one says");
    // The model's chip names the loaded model, and nothing was set in the agent by the engine itself.
    let chip = chat_options::footer("OpenCode", &settings_told(&told)).model.expect("a model chip").chip;
    assert_eq!(chip, "GPT-5.2");
    assert!(!talk.sent_methods().iter().any(|method| method.starts_with("session/set")), "{:?}", talk.sent_methods());
}

#[test]
fn a_picked_option_that_the_agent_loads_at_another_value_is_what_the_next_ask_is_compared_with() {
    // The window's carry (`fork_carry::to_repeat`) asks only for what the Thread does not already have, so the value that the LOADED session says is the one it
    // compares with: a pick that the screen left the session on is not asked again, and one that it did not is.
    let mut talk = Talk::new(Options { resume: Some("ses_screen".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": loaded_at("build", GPT, "default")}));
    let items = settings_told(&talk.heard());
    let model = items.iter().find(|item| item.id == "model").expect("the model");
    assert_eq!(model.current, GPT);
    // Asking for the model that the session already stands at is no change and the agent is not asked.
    let sent = talk.sent.len();
    talk.says(chat::Input::Set { id: "model".into(), value: GPT.into() });
    assert_eq!(talk.sent.len(), sent, "{:?}", talk.sent_methods());
    // Another value is asked of the loaded session.
    talk.says(chat::Input::Set { id: "effort".into(), value: "max".into() });
    let asked = talk.sent.last().unwrap();
    assert_eq!((asked["method"].as_str(), asked["params"]["sessionId"].as_str(), asked["params"]["value"].as_str()), (Some("session/set_config_option"), Some("ses_screen"), Some("max")), "{asked}");
}
