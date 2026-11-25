//! A choice of several that the agent gave a least number of ticks for (`minItems`): the field has it, so that the card keeps `Continue` off until that many are ticked (`chat_ui::ask_card::Draft::can_send`,
//! and its window test `ask_min_ticks`). A count that is none, zero or no whole number is none, and leaves the choice as it always was.

use super::*;

/// The three offers of a choice of several, as omp writes them.
fn items() -> Value {
    json!({"anyOf": [{"const": "docs", "title": "Docs"}, {"const": "tests", "title": "Tests"}, {"const": "lint", "title": "Lint"}]})
}

/// The kind of the one field of a form that asks for `schema`.
fn kind_of(schema: Value) -> Kind {
    let form = form_of(&json!({"mode": "form", "message": "Which?", "requestedSchema": {"type": "object", "properties": {"parts": schema}}})).expect("a form");
    form.fields[0].kind.clone()
}

/// The least number of ticks that the form asks for.
fn fewest_of(schema: Value) -> Option<usize> {
    match kind_of(schema) {
        Kind::Many { fewest, .. } => fewest,
        other => panic!("a choice of several, and this is {other:?}"),
    }
}

#[test]
fn a_choice_of_several_that_says_min_items_two_asks_for_two_ticks() {
    assert_eq!(fewest_of(json!({"type": "array", "minItems": 2, "items": items()})), Some(2));
    // The rest of the field is read as it always was: the offers, and what the agent ticked beforehand.
    let kind = kind_of(json!({"type": "array", "minItems": 2, "items": items(), "default": ["lint"]}));
    assert!(matches!(&kind, Kind::Many { options, default, .. } if options.len() == 3 && default == &[2]), "{kind:?}");
    // The agent's other bounds are not this one: `maxItems` is the agent's own to check, and a bound of letters is no bound of ticks.
    assert_eq!(fewest_of(json!({"type": "array", "maxItems": 2, "minLength": 3, "items": items()})), None);
}

#[test]
fn a_choice_of_several_with_no_min_items_or_one_that_is_no_count_asks_for_none() {
    let said = [
        ("nothing said", json!({"type": "array", "items": items()})),
        ("zero", json!({"type": "array", "minItems": 0, "items": items()})),
        ("words", json!({"type": "array", "minItems": "2", "items": items()})),
        ("a fraction", json!({"type": "array", "minItems": 1.5, "items": items()})),
        ("below zero", json!({"type": "array", "minItems": -1, "items": items()})),
        ("null", json!({"type": "array", "minItems": null, "items": items()})),
    ];
    for (what, schema) in said {
        assert_eq!(fewest_of(schema), None, "{what}");
    }
}
