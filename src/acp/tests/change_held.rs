//! The chip of a setting does not go back to the old value for a moment when omp answers a change (`fix192_real_sweep_faults`, t3, b815). The first
//! real sweep (2026-11-04, row 19) saw three `settings` events for ONE change of the model: the new value at once (the engine tells what was
//! chosen before the agent answers), the OLD value when omp's answer to `session/set_config_option` came with the options as they were, and the new
//! value again when omp said it a moment later in a `config_option_update`. A person saw the chip flick back and forth, and the harness of the real
//! checks (`settled()` of `.par/tools/real_rows.py`) read it as an agent that takes a change and takes it back.
//!
//! omp's card says that its answers hold the old value (`old_value_in_change_answer`), and the engine then holds the setting at what the person
//! chose until the agent says it itself or `CHANGE_UPDATE_WITHIN` of the engine's own clock has gone (no test here sleeps: the clock is the
//! engine's, `Talk::later`). Any other agent's answer is the truth at once, as it always was.

use super::*;

/// An omp's Thread, up, with the model `m1` of `omps_options()` and `m2` to change to.
fn omp_up() -> Talk {
    let mut talk = Talk::new(Options { command: vec!["omp".into(), "acp".into()], ..chatty() });
    talk.up_saying(omps_options());
    talk.heard();
    talk
}

/// The options of `omps_options()` with the model at `model` and the switch `verbose` at `verbose`.
fn options_with(model: &str, verbose: bool) -> Value {
    let mut options = omps_options();
    options["configOptions"][1]["currentValue"] = json!(model);
    options["configOptions"][2]["currentValue"] = json!(verbose);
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

/// What `talk` was told of a red note that says a change did not happen.
fn refusals(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad: true } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn choose_m2(talk: &mut Talk) -> u64 {
    talk.says(chat::Input::Set { id: "model".into(), value: "m2".into() });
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
fn an_answer_with_the_old_value_and_then_the_new_one_never_shows_the_old_one() {
    let mut talk = omp_up();
    let call = choose_m2(&mut talk);
    answers(&mut talk, call, options_with("m1", true));
    says_so(&mut talk, options_with("m2", true));
    let shown = chips(&talk.heard());
    assert!(!shown.is_empty());
    assert!(shown.iter().all(|model| model == "m2"), "the chip says the model that was chosen in every frame: {shown:?}");
    // The hold is over with the agent's own word: nothing is told later, whatever time goes by.
    talk.later(Duration::from_secs(5));
    talk.ev(Ev::Tick);
    let later = talk.heard();
    assert!(chips(&later).is_empty() && refusals(&later).is_empty(), "{later:?}");
    assert!(talk.plain().contains("model: Model Two"), "{}", talk.plain());
}

#[test]
fn an_answer_with_the_old_value_and_no_word_after_it_is_believed_when_the_hold_has_run_out() {
    let mut talk = omp_up();
    let call = choose_m2(&mut talk);
    answers(&mut talk, call, options_with("m1", true));
    assert!(chips(&talk.heard()).iter().all(|model| model == "m2"), "held while the agent may still say it");
    // Within the hold nothing changes, tick after tick.
    talk.later(Duration::from_millis(900));
    talk.ev(Ev::Tick);
    let within = talk.heard();
    assert!(chips(&within).is_empty() && refusals(&within).is_empty(), "{within:?}");
    // Past it the agent's answer is the truth: the chip goes back, and the Thread says that the model did not change, as it does for a refusal.
    talk.later(Duration::from_secs(2));
    talk.ev(Ev::Tick);
    let past = talk.heard();
    assert_eq!(chips(&past), ["m1"], "{past:?}");
    let said = refusals(&past);
    assert_eq!(said.len(), 1, "{past:?}");
    assert!(said[0].starts_with("model did not change to m2: "), "{said:?}");
    // Once: a later tick does not say it again.
    talk.later(Duration::from_secs(5));
    talk.ev(Ev::Tick);
    let again = talk.heard();
    assert!(chips(&again).is_empty() && refusals(&again).is_empty(), "{again:?}");
}

#[test]
fn an_answer_that_already_says_the_new_value_changes_nothing_and_holds_nothing() {
    let mut talk = omp_up();
    let call = choose_m2(&mut talk);
    answers(&mut talk, call, options_with("m2", true));
    let shown = chips(&talk.heard());
    assert!(shown.iter().all(|model| model == "m2"), "{shown:?}");
    talk.later(Duration::from_secs(5));
    talk.ev(Ev::Tick);
    let later = talk.heard();
    assert!(chips(&later).is_empty() && refusals(&later).is_empty(), "nothing was held, so nothing is let go: {later:?}");
}

#[test]
fn a_refusal_puts_the_old_value_back_at_once_as_it_did() {
    let mut talk = omp_up();
    let call = choose_m2(&mut talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32603, "message": "model unavailable"}}));
    let told = talk.heard();
    assert_eq!(chips(&told), ["m2", "m1"], "{told:?}");
    let said = refusals(&told);
    assert!(said.iter().any(|note| note.contains("model unavailable")), "{said:?}");
    talk.later(Duration::from_secs(5));
    talk.ev(Ev::Tick);
    let later = talk.heard();
    assert!(chips(&later).is_empty() && refusals(&later).is_empty(), "nothing was held for a change that was refused: {later:?}");
}

#[test]
fn what_else_the_answer_says_is_learned_at_once_and_only_the_changed_setting_is_held() {
    let mut talk = omp_up();
    let call = choose_m2(&mut talk);
    // The answer has the old model, and a switch that the new model turns off.
    answers(&mut talk, call, options_with("m1", false));
    let told = talk.heard();
    let items = settings_told(&told);
    let current = |id: &str| items.iter().find(|item| item.id == id).map(|item| item.current.clone()).unwrap();
    assert_eq!(current("model"), "m2", "held");
    assert_eq!(current("verbose"), "false", "learned at once, with no hold of its own");
    assert!(chips(&told).iter().all(|model| model == "m2"), "{told:?}");
}

#[test]
fn an_update_that_says_neither_the_old_value_nor_the_chosen_one_is_the_agents_word() {
    let mut talk = omp_up();
    let call = choose_m2(&mut talk);
    answers(&mut talk, call, options_with("m1", true));
    talk.heard();
    // The agent resolved the choice to another model (an alias): what it says is what the setting is, and nothing is held against it.
    let mut other = options_with("m3", true);
    other[1]["options"][0]["options"].as_array_mut().unwrap().push(json!({"value": "m3", "name": "Model Three"}));
    says_so(&mut talk, other);
    assert_eq!(chips(&talk.heard()), ["m3"]);
    talk.later(Duration::from_secs(5));
    talk.ev(Ev::Tick);
    let later = talk.heard();
    assert!(chips(&later).is_empty() && refusals(&later).is_empty(), "{later:?}");
}

#[test]
fn a_second_change_of_the_setting_while_the_first_is_held_ends_the_hold() {
    let mut talk = omp_up();
    let call = choose_m2(&mut talk);
    answers(&mut talk, call, options_with("m1", true));
    talk.heard();
    // The person goes back to the first model before the agent said anything: that is a new change, and it is asked as one.
    talk.says(chat::Input::Set { id: "model".into(), value: "m1".into() });
    assert_eq!(talk.sent.last().unwrap()["params"]["value"], "m1");
    let second = last_id(&talk);
    assert_eq!(chips(&talk.heard()), ["m1"]);
    answers(&mut talk, second, options_with("m1", true));
    talk.later(Duration::from_secs(5));
    talk.ev(Ev::Tick);
    let later = talk.heard();
    assert!(chips(&later).iter().all(|model| model == "m1"), "the hold of the first change did not come back: {later:?}");
    assert!(refusals(&later).is_empty(), "{later:?}");
}

#[test]
fn an_agent_whose_card_does_not_say_it_has_its_answer_taken_as_the_truth_at_once() {
    // A stand-in that is no agent of any card: its answer with the old value is what the settings are, and the chip goes back.
    let mut talk = Talk::new(chatty());
    talk.up_saying(omps_options());
    talk.heard();
    let call = choose_m2(&mut talk);
    answers(&mut talk, call, options_with("m1", true));
    assert_eq!(chips(&talk.heard()), ["m2", "m1"]);
}

#[test]
fn only_omps_card_holds_an_answer_and_for_the_time_it_names() {
    for id in crate::vendors::all() {
        let held = id.spec().acp_quirks.old_value_in_change_answer();
        if *id == crate::vendors::VendorId::Omp {
            assert_eq!(held, Some(Duration::from_millis(1500)), "omp's own update came after about 100 ms: 1.5 s is the room given it");
        } else {
            assert_eq!(held, None, "{id:?}: the answer of every other agent is what its settings are");
        }
    }
}
