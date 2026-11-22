//! What the agent said of each kind of field, read exactly: the bounds and the recommended answer that a property carries, and the shapes of a
//! property that the form reader does not take for a field. The engine's own side of it (what is asked, what is refused, what is sent) is in
//! `acp/tests/omp_form_kinds.rs`.

use super::*;

fn read(properties: Value) -> Option<Form> {
    form_of(&json!({"mode": "form", "message": "Asked", "requestedSchema": {"type": "object", "properties": properties}}))
}

#[test]
fn what_the_agent_says_of_a_field_is_read_as_it_says_it_and_a_bound_that_is_no_number_is_none() {
    let form = read(json!({
        "a_line": {"type": "string", "minLength": 2, "maxLength": 9, "default": "hi"},
        "a_number": {"type": "number", "minimum": -1.5, "maximum": 2, "default": 1},
        "a_whole": {"type": "integer", "minimum": "low", "maximum": null},
        "a_yes": {"type": "boolean", "default": true},
        "a_no": {"type": "boolean", "default": "false"},
    }))
    .expect("a form");
    // The fields stand in the order of their keys.
    let kind = |key: &str| &form.fields.iter().find(|field| field.key == key).expect("a field").kind;
    assert_eq!(kind("a_line"), &Kind::Text { default: Some("hi".to_string()), fewest: Some(2), most: Some(9) });
    assert_eq!(kind("a_number"), &Kind::Number { whole: false, least: Some(-1.5), most: Some(2.0), default: Some(1.0) });
    assert_eq!(kind("a_whole"), &Kind::Number { whole: true, least: None, most: None, default: None });
    assert_eq!(kind("a_yes"), &Kind::Yes { default: Some(true) });
    // A default that is not a boolean is no recommendation.
    assert_eq!(kind("a_no"), &Kind::Yes { default: None });
}

#[test]
fn a_line_is_refused_for_what_the_agent_bounded_and_for_nothing_else() {
    let field = |kind| Field {
        key: "k".into(),
        title: "K".into(),
        note: None,
        notes: Vec::new(),
        kind,
        other: None,
        pictures: Vec::new(),
        spare: None,
        secret: false,
        optional: false,
    };
    let line = field(Kind::Text { default: None, fewest: Some(2), most: Some(4) });
    assert_eq!(line.refused("ab"), None);
    assert_eq!(line.refused("abcd"), None);
    assert_eq!(line.refused("a").as_deref(), Some("the agent takes at least 2 letters here, and this is 1"));
    assert_eq!(line.refused("abcde").as_deref(), Some("the agent takes at most 4 letters here, and this is 5"));
    // The length is counted as the schema's own language counts it, in characters and not in bytes.
    let short = field(Kind::Text { default: None, fewest: None, most: Some(2) });
    assert_eq!(short.refused("\u{e9}\u{e9}"), None);
    assert_eq!(short.refused("\u{e9}\u{e9}\u{e9}").as_deref(), Some("the agent takes at most 2 letters here, and this is 3"));
    let free = field(Kind::Text { default: None, fewest: None, most: None });
    assert_eq!(free.refused(&"x".repeat(100_000)), None);

    let between = field(Kind::Number { whole: true, least: Some(1.0), most: Some(5.0), default: None });
    assert_eq!(between.refused("1"), None);
    assert_eq!(between.refused(" 5 "), None);
    assert_eq!(between.refused("6").as_deref(), Some("the agent takes a number from 1 to 5 here"));
    assert_eq!(between.refused("0").as_deref(), Some("the agent takes a number from 1 to 5 here"));
    // What is no number of the kind is `number_of`'s to refuse, and says nothing here.
    assert_eq!(between.refused("two"), None);
    let above = field(Kind::Number { whole: false, least: Some(0.5), most: None, default: None });
    assert_eq!(above.refused("0.25").as_deref(), Some("the agent takes a number of 0.5 or more here"));
    assert_eq!(above.refused("1e9"), None);
    let below = field(Kind::Number { whole: false, least: None, most: Some(-2.0), default: None });
    assert_eq!(below.refused("-1").as_deref(), Some("the agent takes a number of -2 or less here"));
    // A choice and a yes or no have rows that cannot be out of bounds.
    assert_eq!(field(Kind::Yes { default: None }).refused("anything"), None);
}

#[test]
fn a_bound_or_a_default_is_written_as_a_person_writes_it() {
    assert_eq!(number_words(3.0), "3");
    assert_eq!(number_words(-2.0), "-2");
    assert_eq!(number_words(0.5), "0.5");
    assert_eq!(number_words(1e20), "100000000000000000000");
    assert_eq!(number_words(f64::MIN_POSITIVE), format!("{}", f64::MIN_POSITIVE));
}

#[test]
fn a_property_that_the_protocol_has_no_kind_for_is_no_field_and_so_is_every_form_that_holds_one() {
    assert!(read(json!({"a": {"type": "string"}})).is_some());
    for named in ["object", "null", "file", "", "String", "x-slider"] {
        let held = read(json!({"a": {"type": "string", "title": "A"}, "b": {"type": named, "title": "B"}}));
        // An empty `type` says nothing, as a missing one does, and is read by what else the property says.
        assert_eq!(held.is_some(), named.is_empty(), "{named:?}");
    }
    // A `type` that is no word at all says nothing either, and a list of names (JSON Schema's own) is read by what else the property says.
    assert!(read(json!({"a": {"type": ["string", "null"], "title": "A"}})).is_some());
    assert!(read(json!({"a": {"type": 7, "title": "A"}})).is_some());
    assert!(read(json!({"a": {"title": "A"}})).is_some());
}

#[test]
fn a_choice_that_was_declared_and_offers_nothing_is_no_field_where_a_missing_one_is_a_line() {
    for schema in [
        json!({"type": "string", "enum": []}),
        json!({"type": "string", "enum": [null, 3, {}]}),
        json!({"type": "string", "oneOf": [{"title": ""}]}),
        json!({"type": "array", "items": {"enum": []}}),
        json!({"type": "array"}),
        json!({"type": "array", "items": {"type": "string"}}),
    ] {
        assert!(read(json!({"a": schema})).is_none(), "{schema}");
    }
    let line = read(json!({"a": {"type": "string", "enum": null}})).expect("a null list is none");
    assert!(matches!(line.fields[0].kind, Kind::Text { .. }));
}

#[test]
fn the_same_value_twice_is_one_row_and_the_first_ones_words_stay() {
    let form = read(json!({"a": {"type": "string", "oneOf": [
        {"const": "x", "title": "First", "description": "one"}, {"const": "x", "title": "Second", "description": "two"}, {"const": "y"}]}}))
    .expect("a form");
    let field = &form.fields[0];
    assert!(matches!(&field.kind, Kind::One { options, .. } if options == &[("x".to_string(), "First".to_string()), ("y".to_string(), "y".to_string())]));
    // The notes stay beside their rows.
    assert_eq!(field.notes, ["one", ""]);
    // An empty string is no value: it is left out, as an entry with nothing to say is.
    let form = read(json!({"a": {"type": "string", "enum": ["", "z", ""]}})).expect("a form");
    assert!(matches!(&form.fields[0].kind, Kind::One { options, .. } if options.len() == 1 && options[0].0 == "z"));
}

#[test]
fn a_field_with_no_title_and_no_key_takes_the_words_of_the_form_and_a_form_with_none_is_no_form() {
    let named = read(json!({"": {"type": "string", "enum": ["a", "b"]}})).expect("a form");
    assert_eq!(named.fields[0].title, "Asked");
    assert_eq!(asking(&named, 0), "Asked");
    let nameless = form_of(&json!({"mode": "form", "message": "  ", "requestedSchema": {"properties": {"": {"type": "string", "enum": ["a", "b"]}}}}));
    assert!(nameless.is_none());
    // The key stands in for a title that is blank.
    let keyed = read(json!({"pick": {"type": "string", "title": " \n ", "enum": ["a", "b"]}, "other": {"type": "integer"}})).expect("a form");
    assert_eq!(keyed.fields.iter().map(|field| field.title.as_str()).collect::<Vec<_>>(), ["other", "pick"]);
}
