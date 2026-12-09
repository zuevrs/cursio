//! A value that the agent lists twice in a choice (one model from two sources, one mode in two groups) is ONE row of its menu: picking either does the same, and a menu that said it twice
//! looked like a fault of Cursio's. The first listing of a value stays, in the place it came.

use super::*;
use crate::acp::engine::{fewer_choices, settings_of};

#[test]
fn a_model_that_the_agent_lists_twice_is_one_row_and_the_first_listing_stays() {
    let said = json!([{
        "id": "model", "name": "Model", "type": "select", "category": "model", "currentValue": "b",
        "options": [
            {"value": "a", "name": "Alpha"},
            {"value": "b", "name": "Beta"},
            {"value": "a", "name": "Alpha again"},
            {"value": "c", "name": "Gamma"},
            {"value": "b", "name": "Beta again"}
        ]
    }]);
    let settings = settings_of(Some(&said));
    assert_eq!(settings.len(), 1);
    let rows: Vec<(&str, &str)> = settings[0].choices.iter().map(|choice| (choice.value.as_str(), choice.name.as_str())).collect();
    assert_eq!(rows, [("a", "Alpha"), ("b", "Beta"), ("c", "Gamma")]);
}

#[test]
fn a_list_cut_to_fewer_rows_keeps_the_current_one_and_lists_each_value_once() {
    let choose = |value: &str| chat::Choose { value: value.to_string(), name: value.to_uppercase(), note: String::new(), group: String::new() };
    let said: Vec<chat::Choose> = ["a", "b", "a", "c", "d", "e", "d"].into_iter().map(choose).collect();
    let values = |choices: &[chat::Choose]| choices.iter().map(|choice| choice.value.clone()).collect::<Vec<_>>();
    assert_eq!(values(&fewer_choices(said.clone(), "x", 10)), ["a", "b", "c", "d", "e"], "all of them, once each");
    // Cut to three, the current value `e` (listed last) takes the place of the last that stays.
    assert_eq!(values(&fewer_choices(said, "e", 3)), ["a", "b", "e"]);
}
