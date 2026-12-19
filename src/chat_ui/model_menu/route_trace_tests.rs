//! Models of one name on two routes, traced as a person meets them after choosing one: the first in use, the second picked, the first picked back, and the list made again from the same
//! words (a Thread that is opened again). What a row, the chip and the tip of the chip say is read from the value of the row in use and never from its name, so the two stay two wherever
//! the choice is read. Logic only, with no window: the narrow chip is `window_tests/twin_routes_window.rs`.

use super::{chip_route, chip_route_for};
use crate::chat;
use crate::chat_options::{self, ModelControl, ModelRow};
use crate::chat_ui::model_search::{self, Line};
use crate::chat_ui::view_hunks::chip_tip_lines;

const OPENAI: &str = "openai/gpt-5";
const AZURE: &str = "azure-openai/gpt-5";
const CLAUDE: &str = "anthropic/claude-sonnet-4";

fn setting(current: &str) -> chat::Setting {
    let choose = |value: &str, name: &str, group: &str| chat::Choose { value: value.into(), name: name.into(), note: String::new(), group: group.into() };
    chat::Setting {
        id: "model".into(),
        name: "Model".into(),
        category: "model".into(),
        current: current.into(),
        choices: vec![choose(OPENAI, "GPT-5", "OpenAI"), choose(AZURE, "GPT-5", "Azure OpenAI"), choose(CLAUDE, "Claude Sonnet 4", "Anthropic")],
        note: String::new(),
    }
}

/// The control of the model in use `current`, the way the footer makes it from what the agent said.
fn control(current: &str) -> ModelControl {
    chat_options::footer("Claude", &[setting(current)]).model.expect("the agent lists models")
}

/// What the tip of the chip says of the model, as lines.
fn tip(control: &ModelControl) -> Vec<String> {
    chip_tip_lines(control, "", None, false, false).1
}

/// The values of the rows that a search finds, in the order of the list, with whether each is in use.
fn found(control: &ModelControl, query: &str) -> Vec<(String, bool)> {
    model_search::plan_rows(&control.rows, query)
        .into_iter()
        .filter_map(|line| match line {
            Line::Model(row) => Some((row.value.clone(), row.current)),
            _ => None,
        })
        .collect()
}

fn lit(control: &ModelControl) -> Vec<&str> {
    control.rows.iter().filter(|row: &&ModelRow| row.current).map(|row| row.value.as_str()).collect()
}

#[test]
fn the_row_in_use_and_what_the_chip_says_of_it_follow_the_value_chosen_among_two_of_one_name() {
    let mut chips = Vec::new();
    let mut routes: Vec<(String, String)> = Vec::new();
    let mut tips = Vec::new();
    for (step, current) in [("the first in use", OPENAI), ("the second picked", AZURE), ("the first picked back", OPENAI), ("the list made again", OPENAI)] {
        let control = control(current);
        assert_eq!(lit(&control), [current], "{step}: exactly one row is in use and it is the row of the value");
        assert_eq!(control.chip, "GPT-5", "{step}: the chip is the name that both models have");
        let route = chip_route(&control).unwrap_or_else(|| panic!("{step}: the chip says where the model comes from"));
        chips.push(control.chip.to_string());
        routes.push((route.short, route.whole));
        tips.push(tip(&control));
        // The list under it: the two rows are told apart by a second line, and the model that is not in a pair has none.
        let notes: Vec<Option<String>> = control.rows.iter().map(|row| super::repeats::id_note(&super::repeats::repeating(&control.rows), row)).collect();
        assert!(notes[0].is_some() && notes[1].is_some() && notes[0] != notes[1], "{step}: the rows of the pair carry different notes: {notes:?}");
        assert!(notes[2].is_none(), "{step}: a model with no twin carries none: {notes:?}");
    }
    assert_ne!(routes[0], routes[1], "the routes of the two models differ in the chip");
    assert_ne!(tips[0], tips[1], "and in the tip of the chip: {tips:?}");
    assert_eq!(routes[0], routes[2], "the way back is the first's route again");
    assert_eq!(tips[0], tips[2]);
    assert_eq!(routes[0], routes[3], "and a list that is made again says the same");
    assert_eq!(tips[0], tips[3]);
    assert!(chips.iter().all(|chip| chip == "GPT-5"), "the name alone cannot tell the two apart: {chips:?}");
    assert!(tips[1].iter().any(|line| line.contains(AZURE)), "the tip of the second says its id: {:?}", tips[1]);
}

#[test]
fn a_search_finds_the_two_models_by_the_name_and_each_by_its_provider_and_keeps_what_is_in_use() {
    for current in [OPENAI, AZURE] {
        let control = control(current);
        assert_eq!(found(&control, "gpt-5"), [(OPENAI.to_string(), current == OPENAI), (AZURE.to_string(), current == AZURE)], "by the name that both have");
        assert_eq!(found(&control, "azure"), [(AZURE.to_string(), current == AZURE)], "by the provider of one");
        assert_eq!(found(&control, "azure-openai/gpt"), [(AZURE.to_string(), current == AZURE)], "by its id");
        assert_eq!(found(&control, "anthropic").iter().map(|(value, _)| value.as_str()).collect::<Vec<_>>(), [CLAUDE], "a provider of one model finds it");
    }
}

#[test]
fn the_route_of_a_row_that_is_not_in_use_is_the_route_it_has_once_it_is_chosen() {
    // The Thread writes its line of a choice before the agent takes the choice, from the list as it stands: the first is in use, and the line of the second is read from its row.
    let list = control(OPENAI);
    for value in [OPENAI, AZURE] {
        let once_chosen = chip_route(&control(value)).unwrap_or_else(|| panic!("{value} in use says where it comes from"));
        let in_the_list = chip_route_for(&list.rows, value).unwrap_or_else(|| panic!("the row of {value} says where it comes from"));
        assert_eq!((in_the_list.short, in_the_list.whole), (once_chosen.short, once_chosen.whole), "{value}: the same words before and after the choice");
    }
    assert!(chip_route_for(&list.rows, CLAUDE).is_none(), "a model that has no twin has no route to tell");
    assert!(chip_route_for(&list.rows, "nowhere/none").is_none(), "nor has a value that the list does not have");
}
