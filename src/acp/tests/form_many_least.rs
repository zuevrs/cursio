//! A form's choice of several that the agent gave a least number of ticks for (`minItems`): the window is told how many with the card (`Shape::fewest`), so that `Continue` is off until that many
//! are ticked (`chat_ui::window_tests::ask_min_ticks`). A form that says none, or says what is no count, tells none, and the card is as it was.

use super::*;

/// What omp sends for a choice of several (the shape of `form_many_default::dialog`), with `minItems` where `minimum` is given.
fn dialog(minimum: Option<Value>) -> Value {
    let mut property = json!({"type": "array", "title": "Which parts?",
        "items": {"anyOf": [{"const": "docs", "title": "Docs"}, {"const": "tests", "title": "Tests"}, {"const": "lint", "title": "Lint"}]}});
    if let Some(minimum) = minimum {
        property["minItems"] = minimum;
    }
    json!({"jsonrpc": "2.0", "id": 71, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "message": "Which parts?",
        "requestedSchema": {"type": "object", "properties": {"q0": property}},
    }})
}

/// The shape of the card that the window is shown for that form.
fn the_shape(minimum: Option<Value>) -> chat::Shape {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.hears(dialog(minimum));
    let told = talk.heard();
    told.iter()
        .find_map(|event| match event {
            chat::Event::Ask { shape, .. } => Some(shape.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a question in {told:?}"))
}

#[test]
fn the_card_of_a_choice_of_several_is_told_how_many_ticks_the_agent_asked_for() {
    let shape = the_shape(Some(json!(2)));
    assert_eq!((shape.multi, shape.fewest), (true, 2), "{shape:?}");
}

#[test]
fn a_choice_of_several_that_asks_for_no_least_is_told_none() {
    for minimum in [None, Some(json!(0)), Some(json!("2"))] {
        let shape = the_shape(minimum.clone());
        assert_eq!((shape.multi, shape.fewest), (true, 0), "{minimum:?}: {shape:?}");
    }
}
