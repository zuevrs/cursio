//! What an agent calls its levels, its models and its modes is its own text. An agent in another language (the owner reads
//! Russian) gives names whose letters are two bytes each, and none of the helpers that read a name may cut it by a count of bytes.

use super::*;
use crate::testkit::hostile;

fn setting(current: &str, names: &[(&str, &str)]) -> chat::Setting {
    chat::Setting {
        id: "thought_level".to_string(),
        name: "Thinking".to_string(),
        category: "thought_level".to_string(),
        current: current.to_string(),
        choices: names
            .iter()
            .map(|(value, name)| chat::Choose { value: value.to_string(), name: name.to_string(), note: String::new(), group: String::new() })
            .collect(),
        note: String::new(),
    }
}

#[test]
fn a_level_named_in_russian_is_shown_as_it_was_named() {
    for name in ["Низкий", "Средний", "Высокий", "Мышление", "Очень высокий уровень", "思考レベル高", "Réflexion élevée"] {
        assert_eq!(strip_level_prefix(name), name, "{name}");
        let chip = chip_level_of(&setting("x", &[("x", name)])).unwrap_or_else(|| panic!("no chip for {name}"));
        assert_eq!(chip.to_lowercase(), name.to_lowercase(), "{name}");
    }
}

#[test]
fn the_word_that_names_a_level_is_taken_off_only_where_it_is_that_word() {
    assert_eq!(strip_level_prefix("Thinking: High"), "High");
    assert_eq!(strip_level_prefix("effort: low"), "low");
    assert_eq!(strip_level_prefix("THINKING:max"), "max");
    assert_eq!(strip_level_prefix("  thinking:  medium  "), "medium");
    assert_eq!(strip_level_prefix("Thinking: Высокий"), "Высокий");
    assert_eq!(strip_level_prefix("thinking:"), "");
    assert_eq!(strip_level_prefix("Мышление: высокое"), "Мышление: высокое");
    assert_eq!(strip_level_prefix("think"), "think");
    assert_eq!(strip_level_prefix(""), "");
}

#[test]
fn every_hostile_text_is_the_name_of_a_level_and_no_panic() {
    hostile::each_cut(12, |text, width| {
        let said = strip_level_prefix(text);
        assert!(text.contains(said), "{said:?} is not a part of {text:?}");
        let _ = chip_level_of(&setting("x", &[("x", text)]));
        let _ = capitalize_first(said);
        hostile::assert_cut_whole(text, width, &short(text, width));
        let _ = model_chip_label(text, width);
        let _ = model_chip_label(&format!("{text} (auto, off-peak)"), width);
    });
}
