//! The kinds of field that a form can hold, read to the letter. omp's form dialog (`askDialog`, and the `ask` frame of its `rpc-ui` mode)
//! asks a choice of one, a choice of many and a line of words of the person's own beside it; the protocol's form has five kinds of property in all,
//! and an agent can say more of each than a title: what it recommends, how long a line may be, which numbers it takes. These are the shapes around
//! what omp sends that the engine has to take whole, and what it does with the ones that no agent should send and one might: a field of a kind that
//! is none of the five, a choice with nothing to choose, the same value twice, a field with no words, a very long line, a bound that is broken.

use super::*;

fn elicits(id: u64, message: &str, properties: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "message": message,
        "requestedSchema": {"type": "object", "properties": properties},
    }})
}

fn thread() -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// The question that the window was told of last, among `told`, with what it offers and how it is shaped.
fn ask_in(told: &[chat::Event]) -> Option<(u64, String, Vec<String>, chat::Shape)> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Ask { id, title, offers, shape, .. } => Some((*id, title.clone(), offers.clone(), shape.clone())),
        _ => None,
    })
}

/// What the agent was sent last, which is the answer to the form.
fn answer(talk: &Talk) -> &Value {
    &talk.sent.last().expect("something was sent")["result"]
}

fn errors_in(told: &[chat::Event]) -> Vec<&str> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad: true } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn says_unread(told: &[chat::Event]) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Note { text, .. } if text.starts_with("the agent asked a question that Cursio could not read")))
}

/// The form that the bridge makes of one `ask` frame of omp's `rpc-ui` mode with `question` in it.
fn form_of_ask(question: Value) -> Value {
    let frame = json!({"type": "extension_ui_request", "id": "ui-ask", "method": "ask", "questions": [question]}).to_string();
    let (_, told) = crate::acp::omp_rpc::OmpRpcBridge::new().from_rpc(&frame);
    told.into_iter()
        .find_map(|message| match message {
            Message::Request { params, .. } => Some(params),
            _ => None,
        })
        .expect("a form")
}

#[test]
fn the_recommended_option_of_an_ask_is_the_one_at_its_place_in_the_question_even_where_an_option_before_it_has_no_label() {
    let options = json!([{"label": "A"}, {"description": "an option that has no label"}, {"label": "C"}, {"label": "D"}]);
    let form = form_of_ask(json!({"id": "pick", "question": "Which?", "recommended": 2, "options": options}));
    assert_eq!(form["requestedSchema"]["properties"]["pick"]["default"], "C");
    // The place of an option that was left out is no recommendation, and one past the end is none.
    for (recommended, wanted) in [(0, Some("A")), (1, None), (3, Some("D")), (4, None), (400, None)] {
        let form = form_of_ask(json!({"id": "pick", "question": "Which?", "recommended": recommended, "options": options}));
        assert_eq!(form["requestedSchema"]["properties"]["pick"]["default"].as_str(), wanted, "{recommended}");
    }
}

#[test]
fn a_property_of_a_kind_that_is_none_of_the_five_is_declined_and_never_drawn_as_a_line_of_text() {
    for (at, kind) in ["object", "null", "file", "x-slider"].into_iter().enumerate() {
        let mut talk = thread();
        let properties = json!({"name": {"type": "string", "title": "Name"}, "other": {"type": kind, "title": "Another thing"}});
        talk.hears(elicits(90 + at as u64, "Set it up", properties));
        assert_eq!(answer(&talk), &json!({"action": "decline"}), "{kind}");
        let told = talk.heard();
        assert!(ask_in(&told).is_none(), "{kind}: it was asked as a line of text: {told:?}");
        assert!(says_unread(&told), "{kind}: {told:?}");
        assert!(talk.asks_is_empty(), "{kind}");
    }
}

#[test]
fn a_choice_that_offers_nothing_is_declined_where_a_line_of_text_would_send_a_value_the_agent_does_not_take() {
    let schemas = [
        json!({"type": "array", "title": "Parts", "items": {"type": "string"}}),
        json!({"type": "array", "title": "Parts"}),
        json!({"type": "array", "title": "Parts", "items": {"anyOf": []}}),
        json!({"type": "string", "title": "Part", "enum": []}),
        json!({"type": "string", "title": "Part", "oneOf": [{}, 7, {"const": ""}]}),
        json!({"title": "Part", "enum": 7}),
    ];
    for (at, schema) in schemas.into_iter().enumerate() {
        let mut talk = thread();
        talk.hears(elicits(95 + at as u64, "Which?", json!({"part": schema})));
        assert_eq!(answer(&talk), &json!({"action": "decline"}), "{at}");
        let told = talk.heard();
        assert!(ask_in(&told).is_none() && says_unread(&told), "{at}: {told:?}");
    }
}

#[test]
fn an_entry_of_a_list_that_cannot_be_read_is_left_out_and_the_rest_are_still_a_choice() {
    let mut talk = thread();
    talk.hears(elicits(105, "Which?", json!({"value": {"type": "string", "oneOf": [{"const": "a", "title": "A"}, {}, 7, {"const": "b"}]}})));
    let (_, _, offers, _) = ask_in(&talk.heard()).expect("a question");
    assert_eq!(offers, ["A", "b"]);
}

#[test]
fn a_value_that_is_offered_twice_is_one_row_and_is_sent_once() {
    let mut talk = thread();
    talk.hears(elicits(100, "Which?", json!({"value": {"type": "string", "enum": ["a", "b", "a", "b", "c"]}})));
    let (id, title, offers, _) = ask_in(&talk.heard()).expect("a question");
    assert_eq!((title.as_str(), offers.as_slice()), ("Which?", &["a".to_string(), "b".to_string(), "c".to_string()][..]));
    // Row 2 is the third value, and not the third entry or the fifth.
    talk.says(chat::Input::Answer { ask: id, choice: Some(2) });
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"value": "c"}}));
    // Where any may be marked the value that came twice cannot be sent twice.
    let parts = json!({"type": "array", "items": {"anyOf": [
        {"const": "docs", "title": "Docs"}, {"const": "docs", "title": "Documentation"}, {"const": "tests", "title": "Tests"}]}});
    talk.hears(elicits(101, "Which parts?", json!({"value": parts})));
    let (id, _, offers, _) = ask_in(&talk.heard()).expect("a question");
    assert_eq!(offers, ["Docs", "Tests"]);
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0, 1, 2], text: None });
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"value": ["docs", "tests"]}}));
}

#[test]
fn a_field_that_has_no_words_of_its_own_is_asked_by_what_the_form_says_and_a_form_with_none_is_declined() {
    let mut talk = thread();
    // No key to be called by, and a title that is blank: the form's words are the question.
    talk.hears(elicits(110, "Which branch?", json!({"": {"type": "string", "title": "  ", "enum": ["main", "dev"]}})));
    let (id, title, offers, _) = ask_in(&talk.heard()).expect("a question");
    assert_eq!((title.as_str(), offers.as_slice()), ("Which branch?", &["main".to_string(), "dev".to_string()][..]));
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"": "dev"}}));
    // A blank title with a key is called by the key, and not by blanks.
    talk.hears(elicits(111, "Two things", json!({"a_pick": {"type": "string", "title": "   ", "enum": ["x", "y"]}, "n": {"type": "integer"}})));
    let (_, title, _, _) = ask_in(&talk.heard()).expect("a question");
    assert_eq!(title, "a_pick");
    talk.types(&[0x03]);
    // No words anywhere: nothing that a person could answer.
    talk.hears(elicits(112, "", json!({"": {"type": "string", "enum": ["main", "dev"]}})));
    assert_eq!(answer(&talk), &json!({"action": "decline"}));
    let told = talk.heard();
    assert!(ask_in(&told).is_none() && says_unread(&told), "{told:?}");
}

#[test]
fn a_form_with_no_fields_is_declined_and_said() {
    let mut talk = thread();
    talk.hears(elicits(115, "Nothing to fill in", json!({})));
    assert_eq!(answer(&talk), &json!({"action": "decline"}));
    let told = talk.heard();
    assert!(ask_in(&told).is_none() && says_unread(&told), "{told:?}");
    assert!(talk.asks_is_empty());
}

#[test]
fn ten_thousand_letters_of_free_text_go_to_the_agent_whole_and_what_is_drawn_keeps_to_its_width() {
    let long = "q".repeat(10_000);
    // From the window.
    let mut talk = thread();
    talk.hears(elicits(120, "Describe it", json!({"value": {"type": "string"}})));
    let (id, _, _, _) = ask_in(&talk.heard()).expect("a question");
    talk.says(chat::Input::Reply { ask: id, text: long.clone() });
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"value": long}}));
    assert!(!talk.plain().contains(&"q".repeat(200)), "the line of the answer is a line, not the text");
    // At the terminal: pasted, and sent with Return.
    let mut talk = thread();
    talk.hears(elicits(121, "Describe it", json!({"value": {"type": "string"}})));
    talk.ev(Ev::Key(Key::Paste(long.clone())));
    assert!(!talk.plain().contains(&"q".repeat(200)), "what is typed is drawn within the width");
    talk.types(b"\r");
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"value": long}}));
    assert!(!talk.plain().contains(&"q".repeat(200)), "the line of the answer is a line, not the text");
}

#[test]
fn the_choice_of_words_of_ten_thousand_letters_is_cut_in_the_line_that_says_what_was_chosen() {
    let long = "z".repeat(10_000);
    let mut talk = thread();
    talk.hears(elicits(125, "Which?", json!({"value": {"type": "string", "oneOf": [{"const": "long", "title": long}, {"const": "b", "title": "B"}]}})));
    let (id, _, _, _) = ask_in(&talk.heard()).expect("a question");
    talk.says(chat::Input::Answer { ask: id, choice: Some(0) });
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"value": "long"}}));
    assert!(!talk.plain().contains(&"z".repeat(200)), "{}", talk.plain().len());
}

#[test]
fn a_yes_or_no_begins_on_the_answer_that_the_agent_recommends() {
    let mut talk = thread();
    talk.hears(elicits(130, "Run the tests?", json!({"value": {"type": "boolean", "default": false}})));
    let (_, _, offers, shape) = ask_in(&talk.heard()).expect("a question");
    assert_eq!((offers.as_slice(), shape.pick), (&["Yes".to_string(), "No".to_string()][..], Some(1)));
    // Return, at the terminal, takes the one that the list began on.
    talk.types(b"\r");
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"value": false}}));
    // Where the agent said none, or said yes, it begins on Yes, as it did.
    for (at, properties) in [json!({"type": "boolean"}), json!({"type": "boolean", "default": true})].into_iter().enumerate() {
        talk.hears(elicits(131 + at as u64, "Run the tests?", json!({"value": properties})));
        let (_, _, _, shape) = ask_in(&talk.heard()).expect("a question");
        assert_eq!(shape.pick, Some(0));
        talk.types(b"\r");
        assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"value": true}}));
    }
}

#[test]
fn a_number_outside_the_bounds_that_the_agent_said_is_asked_again_with_the_reason_and_is_never_sent() {
    let mut talk = thread();
    talk.hears(elicits(140, "How many?", json!({"count": {"type": "integer", "title": "How many?", "minimum": 1, "maximum": 5}})));
    let (id, title, _, _) = ask_in(&talk.heard()).expect("a question");
    assert_eq!(title, "How many?");
    for outside in ["9", "0", " -3 "] {
        talk.says(chat::Input::Reply { ask: id, text: outside.into() });
        assert!(!talk.sent.iter().any(|value| value["id"] == 140), "{outside} went to the agent");
        let told = talk.heard();
        assert_eq!(errors_in(&told), ["the agent takes a number from 1 to 5 here"], "{outside}");
        // The same question stands, under the same id.
        assert_eq!(ask_in(&told).map(|ask| (ask.0, ask.1)), Some((id, "How many?".to_string())), "{outside}");
    }
    // A number that is within them is taken, at either bound too.
    talk.says(chat::Input::Reply { ask: id, text: "5".into() });
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"count": 5}}));
    // One bound alone says that one, and a number that is not whole is no whole number.
    talk.hears(elicits(141, "How much?", json!({"v": {"type": "number", "minimum": 0.5}})));
    let (id, _, _, _) = ask_in(&talk.heard()).expect("a question");
    talk.says(chat::Input::Reply { ask: id, text: "0.25".into() });
    assert_eq!(errors_in(&talk.heard()), ["the agent takes a number of 0.5 or more here"]);
    talk.says(chat::Input::Reply { ask: id, text: "0.5".into() });
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"v": 0.5}}));
    talk.hears(elicits(142, "How many?", json!({"v": {"type": "integer", "maximum": 3}})));
    let (id, _, _, _) = ask_in(&talk.heard()).expect("a question");
    talk.says(chat::Input::Reply { ask: id, text: "4".into() });
    assert_eq!(errors_in(&talk.heard()), ["the agent takes a number of 3 or less here"]);
    talk.says(chat::Input::Reply { ask: id, text: "2.5".into() });
    assert!(!talk.sent.iter().any(|value| value["id"] == 142));
    talk.says(chat::Input::Reply { ask: id, text: "-7".into() });
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"v": -7}}));
}

#[test]
fn the_number_that_the_agent_recommends_is_on_the_line_at_the_terminal() {
    let mut talk = thread();
    talk.hears(elicits(145, "How many?", json!({"n": {"type": "integer", "default": 3}})));
    talk.types(b"\r");
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"n": 3}}));
    // A default that is not whole is not put on the line of a whole number.
    talk.hears(elicits(146, "How many?", json!({"n": {"type": "integer", "default": 2.5}})));
    talk.types(b"4\r");
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"n": 4}}));
}

#[test]
fn a_line_of_text_that_has_more_or_fewer_letters_than_the_agent_said_is_asked_again_and_the_words_are_not_in_the_note() {
    let mut talk = thread();
    talk.hears(elicits(150, "A code", json!({"code": {"type": "string", "title": "Code", "minLength": 3, "maxLength": 6}})));
    let (id, _, _, _) = ask_in(&talk.heard()).expect("a question");
    talk.says(chat::Input::Reply { ask: id, text: "ab".into() });
    assert_eq!(errors_in(&talk.heard()), ["the agent takes at least 3 letters here, and this is 2"]);
    talk.says(chat::Input::Reply { ask: id, text: "SECRETWORDS".into() });
    let told = talk.heard();
    assert_eq!(errors_in(&told), ["the agent takes at most 6 letters here, and this is 11"]);
    assert!(!format!("{told:?}").contains("SECRETWORDS"), "the words that were refused are not repeated");
    assert!(!talk.sent.iter().any(|value| value["id"] == 150));
    talk.says(chat::Input::Reply { ask: id, text: "abcdef".into() });
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"code": "abcdef"}}));
    // Letters, not bytes: three letters of two bytes each are three.
    talk.hears(elicits(151, "A code", json!({"code": {"type": "string", "maxLength": 3}})));
    let (id, _, _, _) = ask_in(&talk.heard()).expect("a question");
    talk.says(chat::Input::Reply { ask: id, text: "\u{e9}\u{e9}\u{e9}".into() });
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"code": "\u{e9}\u{e9}\u{e9}"}}));
}

#[test]
fn the_bounds_of_a_form_that_a_person_cannot_meet_are_a_way_out_and_not_a_trap() {
    // A bound that says nothing that can be read (a string, a negative count, a number that is not one) is no bound.
    let mut talk = thread();
    let schema = json!({"type": "string", "minLength": "many", "maxLength": -1});
    talk.hears(elicits(155, "A word", json!({"w": schema})));
    let (id, _, _, _) = ask_in(&talk.heard()).expect("a question");
    talk.says(chat::Input::Reply { ask: id, text: "anything".into() });
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"w": "anything"}}));
    // The way out stands as it did: the window's no lets the form go, whatever its bounds.
    talk.hears(elicits(156, "A code", json!({"code": {"type": "string", "minLength": 3}})));
    let (id, _, _, _) = ask_in(&talk.heard()).expect("a question");
    talk.says(chat::Input::Reply { ask: id, text: "ab".into() });
    assert!(!talk.heard().is_empty() && !talk.asks_is_empty(), "it is asked again");
    talk.says(chat::Input::Answer { ask: id, choice: None });
    assert_eq!(answer(&talk), &json!({"action": "cancel"}));
    assert!(talk.asks_is_empty());
}
