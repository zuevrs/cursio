//! What a window is told of the models of an agent whose list is more than a window takes (b3991): the list comes in the part that fits (`ask_fit::fit_list`), and how many models
//! the agent listed comes with it (`Event::ModelsCut`), so that the menu of models can say that its list is cut and not that the agent has no more.

use super::hostile_third::{own_folder, Window};
use super::*;

/// `count` models as an agent lists the values of its model choice.
fn models(count: usize) -> Vec<Value> {
    (0..count).map(|n| json!({"value": format!("vendor/model-{n}"), "name": format!("Model number {n}"), "description": "a model"})).collect()
}

/// What the window holds after an agent says a session with `count` models.
fn told(count: usize) -> Window {
    let mut talk = Talk::new(Options { cwd: own_folder(), ..chatty() });
    talk.up_saying(json!({"configOptions": [{"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "vendor/model-0", "options": models(count)}]}));
    let mut window = Window::default();
    window.take(&mut talk);
    window
}

#[test]
fn a_list_of_models_that_was_told_in_part_is_told_with_how_many_the_agent_listed_and_a_whole_list_is_told_nothing_of_it() {
    let whole = told(40);
    assert_eq!(whole.log.models_cut, None, "a list that fits in what a window takes is not cut");
    let cut = told(2_000);
    let held = cut.log.settings.iter().find(|setting| setting.id == "model").map(|setting| setting.choices.len()).expect("the model setting is told");
    assert!(held > 0 && held < 2_000, "{held} of the 2000 models fit in what a window takes");
    assert_eq!(cut.log.models_cut, Some((2_000, held)), "the window is told how many models were listed and how many of them it has");
}
