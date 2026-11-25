//! What the second line of a helper's row says of the engine it runs on (`t5` of `build98_g2_threads_small_hands`): the model's chip and the
//! level that it is on, as the agent words them, and nothing at all where the agent does not say.

use super::*;
use crate::chat;
use crate::chat_options::{Footer, ModelControl};

fn footer(chip: &str, level: Option<&str>) -> Footer {
    Footer {
        model: Some(ModelControl {
            id: "model".into(),
            chip: chip.into(),
            level: level.map(str::to_string),
            mark: String::new(),
            searchable: false,
            rows: Vec::new(),
            levels_id: None,
            levels_title: String::new(),
            levels: Vec::new(),
            levels_note: None,
            fast: None,
            context: None,
            forced: None,
            ran: None,
            recommended: Vec::new(),
            efforts: Vec::new(),
        }),
        mode: None,
        others: Vec::new(),
    }
}

#[test]
fn the_line_is_the_model_and_the_level_in_the_agents_own_words() {
    assert_eq!(how_words(&footer("Sonnet 5.5", Some("high"))).as_deref(), Some("Sonnet 5.5 \u{b7} high"));
    assert_eq!(how_words(&footer("GPT-5.5", Some("Extra High"))).as_deref(), Some("GPT-5.5 \u{b7} Extra High"), "the agent's capitals are kept");
}

#[test]
fn a_model_with_no_level_is_the_model_alone() {
    assert_eq!(how_words(&footer("Opus 4.1", None)).as_deref(), Some("Opus 4.1"));
    assert_eq!(how_words(&footer("Opus 4.1", Some("   "))).as_deref(), Some("Opus 4.1"), "a level of blanks is no level");
}

#[test]
fn where_the_agent_does_not_say_what_it_runs_on_there_is_no_line() {
    assert_eq!(how_words(&Footer { model: None, mode: None, others: Vec::new() }), None, "no model control at all");
    assert_eq!(how_words(&footer("", Some("high"))), None, "a level with no model is not a line");
    assert_eq!(how_words(&footer("  ", None)), None, "a chip of blanks says nothing");
}

/// What the Thread's own footer makes of what an agent said (`chat_options::footer`), not a footer written by hand: an agent that lists no
/// model has a chip that is its own name, and that is what once made a line for a helper that says nothing of its model.
#[test]
fn an_agent_that_lists_no_model_gets_no_line_though_its_footer_has_a_chip_with_its_own_name() {
    let none = crate::chat_options::footer("scout", &[]);
    assert!(none.model.as_ref().is_some_and(|model| model.chip == "scout"), "the footer's chip is the agent's name: {:?}", none.model.as_ref().map(|model| &model.chip));
    assert_eq!(how_words(&none), None, "and the name is not a model");
    let setting = |id: &str, category: &str, current: &str, choices: &[(&str, &str)]| chat::Setting {
        id: id.to_string(),
        name: id.to_string(),
        category: category.to_string(),
        current: current.to_string(),
        choices: choices.iter().map(|(value, name)| chat::Choose { value: value.to_string(), name: name.to_string(), note: String::new(), group: String::new() }).collect(),
        note: String::new(),
    };
    let said = [
        setting("model", "model", "m1", &[("m1", "Sonnet 5.5"), ("m2", "Opus 4.1")]),
        setting("effort", "thought_level", "high", &[("default", "Default"), ("high", "high"), ("xhigh", "Extra high")]),
    ];
    assert_eq!(how_words(&crate::chat_options::footer("builder", &said)).as_deref(), Some("Sonnet 5.5 \u{b7} high"), "the same agent, when it does list its model");
}

#[test]
fn words_of_any_script_are_kept_whole_for_the_row_to_cut_at_its_edge() {
    let words = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} cafe\u{301} \u{5E9}\u{5DC}\u{5D5}\u{5DD} \u{1F1F7}\u{1F1FA}";
    assert_eq!(how_words(&footer(words, Some("\u{5D2}\u{5D1}\u{5D4}"))).as_deref(), Some(format!("{words} \u{b7} \u{5D2}\u{5D1}\u{5D4}").as_str()));
}
