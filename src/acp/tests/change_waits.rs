//! What a person chose is theirs until the agent answers the change (`engine/change_waits.rs`). While the answer is awaited the agent may still say the value that the
//! setting had before (an update made before it took the change, or its answer to an earlier choice), and the chip must not go back to it for a moment. The agent's
//! answer, a refusal and the time that a change may wait decide as they always did, and a value that is none of the ones the person moved off is the agent's own word.

use super::*;

/// A Thread of an agent that has no card of its own, up, with the model `m1` of `omps_options()` and `m2` to choose.
fn up() -> Talk {
    let mut talk = Talk::new(chatty());
    talk.up_saying(omps_options());
    talk.heard();
    talk
}

/// The options of `omps_options()` with a third model, and the model at `model`.
fn options_of(model: &str) -> Value {
    let mut options = omps_options();
    options["configOptions"][1]["currentValue"] = json!(model);
    options["configOptions"][1]["options"][0]["options"].as_array_mut().unwrap().push(json!({"value": "m3", "name": "Model Three"}));
    options["configOptions"].clone()
}

/// The model that each `settings` event of `told` says, in the order they came: what the chip showed, one frame after another.
fn chips(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Settings { items } => items.iter().find(|item| item.id == "model").map(|item| item.current.clone()),
            _ => None,
        })
        .collect()
}

/// The red notes that say a change did not happen.
fn refusals(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad: true } if text.contains("did not change") => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn choose(talk: &mut Talk, model: &str) -> u64 {
    talk.says(chat::Input::Set { id: "model".into(), value: model.into() });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/set_config_option");
    last_id(talk)
}

fn answers(talk: &mut Talk, call: u64, options: Value) {
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "result": {"configOptions": options}}));
}

fn says_so(talk: &mut Talk, options: Value) {
    talk.update(json!({"sessionUpdate": "config_option_update", "configOptions": options}));
}

#[test]
fn an_update_that_still_says_the_old_model_does_not_move_the_chip_while_the_change_waits() {
    let mut talk = up();
    let call = choose(&mut talk, "m2");
    says_so(&mut talk, options_of("m1"));
    answers(&mut talk, call, options_of("m2"));
    let shown = chips(&talk.heard());
    assert!(shown.len() >= 2, "the choice and the agent's word are both told: {shown:?}");
    assert!(shown.iter().all(|model| model == "m2"), "the chip says the model that was chosen in every frame: {shown:?}");
    assert!(talk.plain().contains("model: Model Two"), "{}", talk.plain());
}

#[test]
fn the_answer_to_an_earlier_choice_does_not_move_the_chip_off_a_later_one() {
    let mut talk = up();
    let first = choose(&mut talk, "m2");
    let second = choose(&mut talk, "m1");
    answers(&mut talk, first, options_of("m2"));
    let shown = chips(&talk.heard());
    let back = shown.iter().position(|model| model == "m1").expect("the second choice is told");
    assert!(shown[back..].iter().all(|model| model == "m1"), "once the second choice is shown the first one's answer does not bring m2 back: {shown:?}");
    answers(&mut talk, second, options_of("m1"));
    assert!(chips(&talk.heard()).iter().all(|model| model == "m1"));
}

#[test]
fn a_value_that_is_none_of_the_ones_the_person_moved_off_is_the_agents_own_word() {
    let mut talk = up();
    choose(&mut talk, "m2");
    says_so(&mut talk, options_of("m3"));
    assert_eq!(chips(&talk.heard()).last().map(String::as_str), Some("m3"));
}

#[test]
fn a_refusal_still_takes_the_choice_back_at_once() {
    let mut talk = up();
    let call = choose(&mut talk, "m2");
    says_so(&mut talk, options_of("m1"));
    assert!(chips(&talk.heard()).iter().all(|model| model == "m2"));
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32602, "message": "no such model"}}));
    let told = talk.heard();
    assert_eq!(chips(&told).last().map(String::as_str), Some("m1"), "{told:?}");
    assert_eq!(refusals(&told).len(), 1, "{told:?}");
}

#[test]
fn a_choice_that_nobody_answers_is_taken_back_and_waits_for_nothing_after() {
    let mut talk = up();
    choose(&mut talk, "m2");
    says_so(&mut talk, options_of("m1"));
    assert!(chips(&talk.heard()).iter().all(|model| model == "m2"));
    talk.later(CHANGE_WITHIN + Duration::from_secs(1));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert_eq!(chips(&told).last().map(String::as_str), Some("m1"), "{told:?}");
    assert_eq!(refusals(&told).len(), 1, "{told:?}");
    // What the agent says after that is its own word, whatever it says.
    says_so(&mut talk, options_of("m2"));
    assert_eq!(chips(&talk.heard()).last().map(String::as_str), Some("m2"));
}
