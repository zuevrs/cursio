//! A level of effort that only the model that is being changed to offers (`engine/model_wait.rs`). Droid says of its model that `Changing this may also change the available Reasoning Effort
//! options`, and lists the levels of each model (the recorded `session/new` in `src/vendors/traces/droid/droid_read.jsonl`: `auto` has `none`, `custom:Local-Flash-0` has `low`, `high` and
//! `max`). The protocol answers `session/set_config_option` with the whole new `configOptions`; no recording of Droid has that answer yet, so it is the shape that the stand-ins here give it.
//! A start by a profile (`--model B --effort max`) judged `max` against the levels of the model that the agent began in, A, which has only `low` and `high`: the level was left out with a line
//! that said so, and the Thread began at the agent's own level. Now the level waits for B's answer, is judged against the list that answer brings, and is asked before the first turn; the same
//! for a Thread that is woken, or begun again on another account, which is asked for the model it had and then for its level. A refusal of the model, no answer, and an answer that lists nothing
//! (Gemini's `{}`: it says that the call was taken, and nothing of what the model offers) leave the level judged against the list that there is, and no chip says a level that nobody offered.
//! The stand-ins are the frames of those agents as the recordings of this tree have them; no agent runs, so what a real server does with the next request in the model that was asked for is not
//! shown here, only what is sent to it and what the Thread says.

use super::dialect_helpers::{ends_turn, say, setting, thread_of, values};
use super::gemini_dialect;
use super::*;
use crate::sessions::Product;
use crate::vendors::VendorId;

pub(super) const A: &str = "model-a";
pub(super) const B: &str = "model-b";

fn select(id: &str, name: &str, category: &str, current: &str, choices: &[(&str, &str)]) -> Value {
    json!({
        "id": id,
        "name": name,
        "category": category,
        "type": "select",
        "currentValue": current,
        "options": choices.iter().map(|(value, shown)| json!({ "value": value, "name": shown })).collect::<Vec<_>>(),
    })
}

/// What Droid lists of a session in `model` with its effort at `effort`: its autonomy level, its model, and the reasoning effort of THAT model (`low` and `high` for A, and `max` besides for B).
fn droid_lists(model: &str, effort: &str) -> Vec<Value> {
    let levels: &[(&str, &str)] = if model == B { &[("low", "Low"), ("high", "High"), ("max", "Max")] } else { &[("low", "Low"), ("high", "High")] };
    vec![
        select(
            "autonomy_level",
            "Autonomy Level",
            "mode",
            "auto-medium",
            &[("normal", "Auto (Off)"), ("spec", "Spec"), ("auto-low", "Auto (Low)"), ("auto-medium", "Auto (Medium)"), ("auto-high", "Auto (High)")],
        ),
        select("model", "Model", "model", model, &[(A, "Model A"), (B, "Model B")]),
        select("reasoning_effort", "Reasoning Effort", "thought_level", effort, levels),
    ]
}

fn droid_line() -> Vec<String> {
    ["droid", "exec", "--output-format", "acp-daemon"].iter().map(|word| word.to_string()).collect()
}

/// What a real Droid answers to `initialize` (the shape of `droid_dialect.rs`): a session that can be loaded again, which is how a Thread of it wakes.
fn droid_hello() -> Value {
    json!({
        "protocolVersion": 1,
        "agentInfo": {"name": "@factory/cli", "title": "Factory Droid", "version": "1.14.0"},
        "agentCapabilities": {
            "loadSession": true,
            "promptCapabilities": {"image": true, "embeddedContext": true},
            "mcpCapabilities": {"http": true, "sse": true},
            "sessionCapabilities": {"close": {}, "fork": {}, "list": {}, "resume": {}},
        },
        "authMethods": [{"id": "device-pairing", "name": "Login"}, {"id": "factory-api-key", "name": "Factory API Key"}],
    })
}

/// A Thread of Droid begun by a profile that has the first message: the session is made in the model A, at `high`.
fn begun_in_a() -> Talk {
    let mut talk = Talk::new(Options { command: droid_line(), prompt: Some("first".into()), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": droid_hello()}));
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1", "configOptions": droid_lists(A, "high")}}));
    talk
}

/// The profile `--model B --effort max`.
pub(super) fn profile_b_at_max() {
    super::super::options::remember_parsed_model(Some(B.into()));
    super::super::options::remember_parsed_choices(Some("max".into()), None);
}

pub(super) fn answer(talk: &mut Talk, call: u64, options: Vec<Value>) {
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "result": {"configOptions": options}}));
}

pub(super) fn refuse(talk: &mut Talk, call: u64) {
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32602, "message": "no such model"}}));
}

pub(super) fn ask(id: &str, value: &str) -> (String, String) {
    (id.to_string(), value.to_string())
}

/// What was asked of the agent as a change of a setting, in the order it was asked.
pub(super) fn asked(talk: &Talk) -> Vec<(String, String)> {
    talk.sent
        .iter()
        .filter(|sent| sent["method"] == "session/set_config_option")
        .map(|sent| (sent["params"]["configId"].as_str().unwrap_or_default().to_string(), sent["params"]["value"].as_str().unwrap_or_default().to_string()))
        .collect()
}

/// What the chip of a setting says now.
pub(super) fn chip(talk: &Talk, id: &str) -> String {
    let items = settings_told(&talk.chat);
    setting(&items, id).current.clone()
}

/// The levels that the effort chip offers now.
pub(super) fn levels(talk: &Talk) -> Vec<String> {
    let items = settings_told(&talk.chat);
    values(setting(&items, "reasoning_effort")).iter().map(|level| level.to_string()).collect()
}

/// The notes that a window was told, quiet or red, that name `word`.
pub(super) fn notes(talk: &Talk, red: bool, word: &str) -> Vec<String> {
    talk.chat
        .iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad } if *bad == red && text.contains(word) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn an_effort_that_only_the_model_asked_for_offers_waits_for_its_answer_and_is_asked_before_the_first_turn() {
    profile_b_at_max();
    let mut talk = begun_in_a();
    // The model is asked at once. The levels that are up are A's, which has no `max`, so the level waits, and nothing is said of it and nothing is sent past the model.
    assert_eq!(asked(&talk), [ask("model", B)], "{:?}", talk.sent);
    assert!(prompts_sent(&talk).is_empty(), "the first message does not go before the level is asked: {:?}", talk.sent);
    assert!(notes(&talk, false, "`max`").is_empty(), "no word is said of the level before the model has answered: {:?}", talk.chat);
    // B's answer is the whole new list: B's levels, and `high` as B begins in. The level is judged against it, asked, and the first message goes after it, in that order.
    let model_call = last_id(&talk);
    answer(&mut talk, model_call, droid_lists(B, "high"));
    assert_eq!(asked(&talk), [ask("model", B), ask("reasoning_effort", "max")], "{:?}", talk.sent);
    assert_eq!(prompts_sent(&talk), ["first"]);
    let methods = talk.sent_methods();
    assert_eq!(methods[2..], ["session/set_config_option", "session/set_config_option", "session/prompt"], "{methods:?}");
    assert!(notes(&talk, false, "`max`").is_empty(), "the level was not left out: {:?}", talk.chat);
    // The agent takes the level: the chip says it, and the levels are B's.
    let effort_call = talk.sent[3]["id"].as_u64().expect("the request of the level has a number");
    answer(&mut talk, effort_call, droid_lists(B, "max"));
    assert_eq!((chip(&talk, "model"), chip(&talk, "reasoning_effort")), (B.to_string(), "max".to_string()));
    assert_eq!(levels(&talk), ["low", "high", "max"]);
    assert_eq!(talk.exit, None);
}

#[test]
fn an_answer_that_lists_nothing_says_that_the_call_was_taken_and_no_level_of_the_new_model_so_the_level_is_judged_by_the_list_there_is() {
    profile_b_at_max();
    let mut talk = begun_in_a();
    let model_call = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": model_call, "result": {}}));
    // Nothing is asked of a level that the list does not hold: the empty answer is no proof that the model has it.
    assert_eq!(asked(&talk), [ask("model", B)], "{:?}", talk.sent);
    assert_eq!(prompts_sent(&talk), ["first"], "what waited goes on its way once the answer is in");
    let said = notes(&talk, false, "`max`");
    let [text] = &said[..] else { panic!("one quiet line and no more: {:?}", talk.chat) };
    assert!(text.contains("Droid") && text.contains("low, high"), "it names the agent and the levels that the list has: {text}");
    // The chip says the model that was chosen, as it did before the answer, and the levels are the ones that the agent said.
    assert_eq!((chip(&talk, "model"), chip(&talk, "reasoning_effort")), (B.to_string(), "high".to_string()));
    assert_eq!(levels(&talk), ["low", "high"]);
}

#[test]
fn a_model_that_is_refused_leaves_both_chips_on_what_the_agent_holds_and_no_level_is_asked() {
    profile_b_at_max();
    let mut talk = begun_in_a();
    let model_call = last_id(&talk);
    refuse(&mut talk, model_call);
    assert_eq!(asked(&talk), [ask("model", B)], "a level of a model that was refused is not asked: {:?}", talk.sent);
    assert_eq!((chip(&talk, "model"), chip(&talk, "reasoning_effort")), (A.to_string(), "high".to_string()));
    assert_eq!(levels(&talk), ["low", "high"]);
    assert_eq!(notes(&talk, true, "did not change").len(), 1, "the refusal is said once, red: {:?}", talk.chat);
    assert_eq!(notes(&talk, false, "`max`").len(), 1, "and the level that was left out is said once, quiet: {:?}", talk.chat);
    assert_eq!(prompts_sent(&talk), ["first"], "the first message goes on the model that the agent holds");
}

#[test]
fn a_model_that_nobody_answers_is_taken_back_and_the_level_is_judged_by_the_list_there_is() {
    profile_b_at_max();
    let mut talk = begun_in_a();
    assert!(prompts_sent(&talk).is_empty());
    talk.later(CHANGE_WITHIN + Duration::from_secs(1));
    talk.ev(Ev::Tick);
    assert_eq!(asked(&talk), [ask("model", B)], "{:?}", talk.sent);
    assert_eq!((chip(&talk, "model"), chip(&talk, "reasoning_effort")), (A.to_string(), "high".to_string()));
    assert_eq!(notes(&talk, true, "did not change").len(), 1, "{:?}", talk.chat);
    assert_eq!(notes(&talk, false, "`max`").len(), 1, "{:?}", talk.chat);
    assert_eq!(prompts_sent(&talk), ["first"], "what waited is not held for an answer that does not come");
    assert_eq!(talk.exit, None);
}

#[test]
fn a_level_that_the_agent_refuses_goes_back_to_where_the_new_model_began_and_the_thread_says_so() {
    profile_b_at_max();
    let mut talk = begun_in_a();
    let model_call = last_id(&talk);
    answer(&mut talk, model_call, droid_lists(B, "high"));
    let effort_call = talk.sent[3]["id"].as_u64().expect("the request of the level has a number");
    refuse(&mut talk, effort_call);
    assert_eq!(chip(&talk, "reasoning_effort"), "high", "the chip is not left on a level that the agent did not take");
    assert_eq!(chip(&talk, "model"), B);
    assert_eq!(levels(&talk), ["low", "high", "max"], "the levels are those of the model that the agent is in");
    assert_eq!(notes(&talk, true, "did not change").len(), 1, "{:?}", talk.chat);
}

/// A Thread of Droid that the person left in the model B at `max` (the session was made in it, and one turn was had), that was let go of to save memory and is woken by a message: the agent is
/// up again and loads the session as it keeps it, in the model A at `high`.
fn woken_to_a() -> Talk {
    let mut talk = Talk::new(Options { command: droid_line(), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": droid_hello()}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1", "configOptions": droid_lists(B, "max")}}));
    say(&mut talk, "hi");
    ends_turn(&mut talk, "end_turn");
    talk.heard();
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 1, "the program is let go of");
    say(&mut talk, "again");
    assert_eq!(talk.wakes, ["s1"], "and begun again for the session it had");
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": droid_hello()}));
    let load = talk.sent.last().expect("the session is asked for").clone();
    assert_eq!(load["method"], "session/load", "{load}");
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "result": {"configOptions": droid_lists(A, "high")}}));
    talk
}

#[test]
fn a_thread_that_wakes_is_asked_for_its_model_first_and_for_its_level_after_the_answer_and_the_message_that_waited_goes_after_both() {
    let mut talk = woken_to_a();
    // The level that the Thread had is not in the list of the model that the session came back in: it waits for the answer to the model.
    assert_eq!(asked(&talk), [ask("model", B)], "{:?}", talk.sent);
    assert_eq!(prompts_sent(&talk), ["hi"], "the message that waited does not go before the level is asked");
    let model_call = last_id(&talk);
    answer(&mut talk, model_call, droid_lists(B, "high"));
    assert_eq!(asked(&talk), [ask("model", B), ask("reasoning_effort", "max")], "{:?}", talk.sent);
    assert_eq!(prompts_sent(&talk), ["hi", "again"]);
    let methods = talk.sent_methods();
    assert_eq!(methods[methods.len() - 3..], ["session/set_config_option", "session/set_config_option", "session/prompt"], "{methods:?}");
}

#[test]
fn a_thread_that_wakes_and_is_refused_its_model_shows_what_the_agent_holds_and_asks_for_no_level() {
    let mut talk = woken_to_a();
    let model_call = last_id(&talk);
    refuse(&mut talk, model_call);
    assert_eq!(asked(&talk), [ask("model", B)], "{:?}", talk.sent);
    assert_eq!((chip(&talk, "model"), chip(&talk, "reasoning_effort")), (A.to_string(), "high".to_string()));
    assert_eq!(levels(&talk), ["low", "high"]);
    assert_eq!(prompts_sent(&talk), ["hi", "again"], "what waited goes on the model that the agent holds");
}

#[test]
fn an_empty_answer_of_gemini_for_its_model_is_no_list_of_levels_so_no_level_is_asked_and_one_line_says_so() {
    super::super::options::remember_parsed_model(Some("gemini-3-pro-preview".into()));
    super::super::options::remember_parsed_choices(Some("max".into()), None);
    let mut talk = Talk::new(Options { prompt: Some("first".into()), ..thread_of(VendorId::Gemini) });
    talk.ev(Ev::Start);
    talk.hears(gemini_dialect::hello(1));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": gemini_dialect::session()}));
    // Gemini is asked for its model in its own words, and the first message waits for the answer.
    assert_eq!(talk.sent[2]["method"], "session/set_model", "{:?}", talk.sent);
    assert_eq!(talk.sent[2]["params"]["modelId"], "gemini-3-pro-preview");
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent);
    // It answers `{}`: the call was taken, which is all that this says. It lists no effort, so none is asked, and the Thread says once that it has none.
    let call = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "result": {}}));
    assert!(asked(&talk).is_empty(), "no request for a level that Gemini does not list: {:?}", talk.sent);
    assert_eq!(prompts_sent(&talk), ["first"]);
    let said = notes(&talk, false, "`max`");
    let [text] = &said[..] else { panic!("one quiet line and no more: {:?}", talk.chat) };
    assert!(text.contains("offers no effort"), "{text}");
    assert_eq!(chip(&talk, "model"), "gemini-3-pro-preview", "the chip says the model that was chosen: the empty answer shows that the call was taken, not that the model ran");
}

/// A time to give the store of accounts: it keeps names, and nothing here reads it back.
const NOW: i64 = 1_760_000_000;

#[test]
fn an_agent_that_is_begun_again_on_another_account_is_asked_for_the_model_first_and_for_its_level_after_the_answer() {
    // Two accounts in a folder of the test's own, and a program that no card knows, as `account_restart.rs` has them; nothing of this machine is read.
    let scratch = crate::testkit::scratch::Scratch::new("effort-after-model-account");
    let base = scratch.create().join("accounts");
    for name in ["alpha", "work"] {
        crate::accounts::add_in(&base, Product::Claude, name, NOW).unwrap();
    }
    let dir = |name: &str| crate::accounts::profile_dir_in(&base, Product::Claude, name);
    let mut talk = Talk::new(Options { command: vec!["/opt/fake/fake_claude_acp".into()], ..chatty() });
    talk.engine.watch_account(base.clone(), Product::Claude, Some(dir("alpha")));
    // The Thread is in the model B at `max`, as the person chose it.
    talk.up_saying(json!({"configOptions": droid_lists(B, "max")}));
    talk.heard();
    crate::accounts::use_profile_in(&base, Product::Claude, "work", NOW).unwrap();
    say(&mut talk, "and then this");
    assert_eq!(talk.restarts, 1, "the agent is begun again for the turn");
    talk.ev(Ev::Restarted(Ok(Some(dir("work")))));
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": {
        "protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {}, "authMethods": [],
    }}));
    assert_eq!(talk.sent.last().expect("sent")["method"], "session/new");
    // The new account's session begins in the model A at `high`: what the chips showed is asked of it, the model first, and the level waits for the model's answer.
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": {"sessionId": "s2", "configOptions": droid_lists(A, "high")}}));
    assert_eq!(asked(&talk), [ask("model", B)], "{:?}", talk.sent);
    assert!(prompts_sent(&talk).is_empty(), "the turn that waited does not begin before the level is asked: {:?}", talk.sent);
    let model_call = last_id(&talk);
    answer(&mut talk, model_call, droid_lists(B, "high"));
    assert_eq!(asked(&talk), [ask("model", B), ask("reasoning_effort", "max")], "{:?}", talk.sent);
    assert_eq!(prompts_sent(&talk), ["and then this"]);
    let methods = talk.sent_methods();
    assert_eq!(methods[methods.len() - 3..], ["session/set_config_option", "session/set_config_option", "session/prompt"], "{methods:?}");
}

// What the person picks while a choice waits for the model's answer is the later word: the choice is not asked over it. The frames are the stand-ins' own, as above.

/// The person picks `value` for the setting `id`, on a chip.
fn pick(talk: &mut Talk, id: &str, value: &str) {
    talk.says(chat::Input::Set { id: id.into(), value: value.into() });
}

#[test]
fn a_level_that_the_person_picks_while_the_model_is_awaited_is_not_asked_over_by_the_one_the_profile_gave() {
    profile_b_at_max();
    let mut talk = begun_in_a();
    let model_call = last_id(&talk);
    // The chip lists A's levels while the model waits, and the person moves it to `low`: that is asked at once, behind the model, and the first message still waits for the model's answer.
    pick(&mut talk, "reasoning_effort", "low");
    let effort_call = last_id(&talk);
    assert_eq!(asked(&talk), [ask("model", B), ask("reasoning_effort", "low")], "{:?}", talk.sent);
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent);
    // B's answer lists `max`, but the profile's level was said before the pick: asked after it, it would undo the pick and the chip would show a level that the person moved off.
    answer(&mut talk, model_call, droid_lists(B, "high"));
    assert_eq!(asked(&talk), [ask("model", B), ask("reasoning_effort", "low")], "{:?}", talk.sent);
    assert_eq!(prompts_sent(&talk), ["first"], "what waited goes once the model has answered");
    assert_eq!((chip(&talk, "model"), chip(&talk, "reasoning_effort")), (B.to_string(), "low".to_string()), "the chip keeps the person's level until the agent answers it");
    answer(&mut talk, effort_call, droid_lists(B, "low"));
    assert_eq!((chip(&talk, "model"), chip(&talk, "reasoning_effort")), (B.to_string(), "low".to_string()));
    assert_eq!(levels(&talk), ["low", "high", "max"]);
    assert!(notes(&talk, false, "`max`").is_empty(), "a level that was let go of is not said to be left out: {:?}", talk.chat);
}

#[test]
fn a_level_that_the_person_picks_while_a_woken_thread_waits_for_its_model_is_not_asked_over_by_the_one_it_had() {
    let mut talk = woken_to_a();
    let model_call = last_id(&talk);
    assert_eq!(asked(&talk), [ask("model", B)], "{:?}", talk.sent);
    pick(&mut talk, "reasoning_effort", "low");
    answer(&mut talk, model_call, droid_lists(B, "high"));
    assert_eq!(asked(&talk), [ask("model", B), ask("reasoning_effort", "low")], "the `max` that the Thread had is not asked over the pick: {:?}", talk.sent);
    assert_eq!(prompts_sent(&talk), ["hi", "again"], "the message that waited goes once the model has answered");
    assert_eq!((chip(&talk, "model"), chip(&talk, "reasoning_effort")), (B.to_string(), "low".to_string()));
}

#[test]
fn a_model_that_the_person_picks_while_the_profile_waits_for_its_model_gets_no_level_of_the_profile() {
    profile_b_at_max();
    let mut talk = begun_in_a();
    let first_call = last_id(&talk);
    // The chip shows B, the model that was asked for. The person picks A, which is not that model: the level was meant for B.
    pick(&mut talk, "model", A);
    let second_call = last_id(&talk);
    assert_eq!(asked(&talk), [ask("model", B), ask("model", A)], "{:?}", talk.sent);
    answer(&mut talk, first_call, droid_lists(B, "high"));
    assert!(prompts_sent(&talk).is_empty(), "the first message waits for the answer to the model that was asked last: {:?}", talk.sent);
    answer(&mut talk, second_call, droid_lists(A, "high"));
    assert_eq!(asked(&talk), [ask("model", B), ask("model", A)], "{:?}", talk.sent);
    assert_eq!(prompts_sent(&talk), ["first"]);
    assert_eq!((chip(&talk, "model"), chip(&talk, "reasoning_effort")), (A.to_string(), "high".to_string()));
    assert_eq!(levels(&talk), ["low", "high"]);
    assert!(notes(&talk, false, "`max`").is_empty(), "no line says that A offers no level that nobody asked A for: {:?}", talk.chat);
}

#[test]
fn a_pick_of_another_setting_while_the_model_is_awaited_leaves_the_level_of_the_profile_to_be_asked() {
    profile_b_at_max();
    let mut talk = begun_in_a();
    let model_call = last_id(&talk);
    pick(&mut talk, "autonomy_level", "auto-high");
    answer(&mut talk, model_call, droid_lists(B, "high"));
    assert_eq!(asked(&talk), [ask("model", B), ask("autonomy_level", "auto-high"), ask("reasoning_effort", "max")], "{:?}", talk.sent);
    assert_eq!(prompts_sent(&talk), ["first"]);
}

#[test]
fn a_pick_of_the_model_that_the_chip_already_shows_leaves_the_level_of_the_profile_to_be_asked() {
    profile_b_at_max();
    let mut talk = begun_in_a();
    let model_call = last_id(&talk);
    pick(&mut talk, "model", B);
    assert_eq!(asked(&talk), [ask("model", B)], "the model is not asked twice: {:?}", talk.sent);
    answer(&mut talk, model_call, droid_lists(B, "high"));
    assert_eq!(asked(&talk), [ask("model", B), ask("reasoning_effort", "max")], "{:?}", talk.sent);
    assert_eq!(prompts_sent(&talk), ["first"]);
}
