//! The yes/no cards of omp's `<booldeck>` (omp 19.4's `ask` with a deck of `<card name>`s: its own window has a person swipe each one right for a yes, left for a no and up to skip). A Thread
//! has no swipe, so each card is one row of the card that every agent's questions get, worded by the deck's own `yes` and `no`, and the answer goes back as omp's own window sends it: `true` or
//! `false` under the name of each card that was answered, and nothing for one that was left alone. `DECK` is word for word the deck in omp's own description of the tool (`ask.md` of 19.4.9);
//! no real omp is run by a test.

use super::*;
use crate::acp::omp_form::{Answered, answered, card};
use crate::acp::omp_rpc::OmpRpcBridge;

/// The deck of omp's own description of its `ask` tool: a line before it, a diagram and a line in the first card, a picture and a line in the second, and `Fix` and `Ignore` for the sides.
const DECK: &str = concat!(
    "<form>\n",
    "  <p>Which findings should I fix?</p>\n",
    "  <booldeck yes=\"Fix\" no=\"Ignore\">\n",
    "    <card name=\"n_plus_one\">\n",
    "      <pre class=\"mermaid\">flowchart LR\n",
    "  orders --> q1\n",
    "  orders --> q2</pre>\n",
    "      <p>N+1 queries in /orders</p>\n",
    "    </card>\n",
    "    <card name=\"stale_badge\"><img src=\"shots/badge.png\" alt=\"Badge after logout\"><p>Badge count lags after logout</p></card>\n",
    "  </booldeck>\n",
    "</form>"
);

fn accept(content: Value) -> Value {
    json!({"action": "accept", "content": content})
}

/// The data that omp is sent for an answer, where it is sent at once.
fn data_of(page: &str, content: Value) -> Value {
    match answered(page, None, &accept(content)) {
        Answered::Data(data) => Value::Object(data),
        other => panic!("data was wanted: {other:?}"),
    }
}

/// The words of the two sides of a card's row: its `oneOf` titles.
fn sides(property: &Value) -> Vec<String> {
    property["oneOf"].as_array().expect("a list of sides").iter().map(|side| side["title"].as_str().expect("words").to_string()).collect()
}

#[test]
fn the_deck_of_omps_own_description_is_two_rows_under_the_words_that_stand_before_it() {
    let asked = card(DECK, None).expect("a deck is a card");
    assert_eq!(asked.message, "Which findings should I fix?", "the words around the deck head the card, as they head omp's own window");
    let properties = asked.schema["properties"].as_object().expect("properties");
    let mut keys: Vec<&str> = properties.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["c0", "c1"], "one row for each card, and no line of words of their own beside it");
    assert_eq!(asked.schema["required"], json!([]), "no card is required: one that is left alone is skipped");
    let first = &properties["c0"];
    assert_eq!((first["type"].as_str(), first["title"].as_str()), (Some("string"), Some("N+1 queries in /orders")), "the first line of text is the question");
    assert_eq!(first["description"], "flowchart LR\n  orders --> q1\n  orders --> q2", "the diagram stays as the text that it is");
    assert_eq!(sides(first), ["Fix", "Ignore"], "the sides are worded by the deck");
    assert_eq!((first["oneOf"][0]["const"].as_str(), first["oneOf"][1]["const"].as_str()), (Some("yes"), Some("no")));
    assert!(first.get("default").is_none(), "nothing is chosen until the person chooses");
    let second = &properties["c1"];
    assert_eq!(second["title"], "Badge count lags after logout");
    assert_eq!(second["description"], "Badge after logout", "a picture is not drawn, and the words that it has stand in its place");
    assert_eq!(sides(second), ["Fix", "Ignore"]);
}

#[test]
fn two_cards_answered_one_yes_and_one_left_alone_make_one_key_and_a_no_is_a_false() {
    assert_eq!(data_of(DECK, json!({"c0": "yes"})), json!({"n_plus_one": true}), "the card that was left alone has no key at all");
    assert_eq!(data_of(DECK, json!({"c1": "no"})), json!({"stale_badge": false}), "a no is a false, and it is a key");
    assert_eq!(data_of(DECK, json!({"c0": "no", "c1": "yes"})), json!({"n_plus_one": false, "stale_badge": true}));
    assert_eq!(data_of(DECK, json!({})), json!({}), "no card answered is no key");
}

#[test]
fn the_words_of_the_sides_are_the_cards_own_then_the_decks_then_yes_and_no() {
    let page = concat!(
        "<form><booldeck yes=\"  Fix   it \" no=\" \">",
        "<card name=\"a\"><p>First?</p></card>",
        "<card name=\"b\" yes=\"Ship\" no=\"Hold\"><p>Second?</p></card>",
        "<card name=\"c\" no=\"Never\"><p>Third?</p></card>",
        "</booldeck></form>"
    );
    let asked = card(page, None).expect("a card");
    let properties = &asked.schema["properties"];
    assert_eq!(sides(&properties["c0"]), ["Fix it", "No"], "the words of a `yes` are on one line, and a blank `no` says nothing, so the plain word stands");
    assert_eq!(sides(&properties["c1"]), ["Ship", "Hold"], "a card's own words come before the deck's");
    assert_eq!(sides(&properties["c2"]), ["Fix it", "Never"]);
    // A deck that says nothing about its sides is asked in the plain words.
    let plain = card("<form><booldeck><card name=\"a\"><p>Q?</p></card></booldeck></form>", None).expect("a card");
    assert_eq!(sides(&plain.schema["properties"]["c0"]), ["Yes", "No"]);
    assert_eq!(plain.message, "Q?", "a deck of one card with no words around it is asked by the card's own question");
}

#[test]
fn a_card_that_is_only_a_picture_is_asked_by_the_words_of_the_picture_and_never_fails() {
    let page = concat!(
        "<form><booldeck>",
        "<card name=\"shot\"><img src=\"a.png\" alt=\" A badge \"></card>",
        "<card name=\"blank\"><img src=\"b.png\"></card>",
        "<card name=\"chart\"><svg aria-label=\"A chart\"><title>ignored</title></svg></card>",
        "<card name=\"titled\"><svg><title>  The   chart </title></svg></card>",
        "<card name=\"empty\"></card>",
        "</booldeck></form>"
    );
    let asked = card(page, None).expect("a card");
    let properties = &asked.schema["properties"];
    let question = |key: &str| properties[key]["title"].as_str().map(str::to_string);
    assert_eq!(question("c0").as_deref(), Some("A badge"));
    assert_eq!(question("c1").as_deref(), Some("blank"), "a picture with no words leaves the name of the card to ask by");
    assert_eq!(question("c2").as_deref(), Some("A chart"), "the label of a picture is its words, before its title");
    assert_eq!(question("c3").as_deref(), Some("The chart"));
    assert_eq!(question("c4").as_deref(), Some("empty"), "a card with nothing in it is asked by its name");
    for key in ["c0", "c1", "c2", "c3", "c4"] {
        assert!(properties[key].get("description").is_none(), "the picture is the question and there is nothing else to say: {key}");
    }
    assert_eq!(data_of(page, json!({"c0": "yes", "c4": "no"})), json!({"shot": true, "empty": false}));
}

#[test]
fn a_control_in_a_card_is_dropped_and_a_card_with_no_name_or_a_name_that_is_taken_is_not_asked() {
    let page = concat!(
        "<form><booldeck>",
        "<card name=\"a\"><p>First?</p><label>Why <input name=\"why\"></label><fieldset><legend>Legend</legend><p>Inside</p></fieldset></card>",
        "<card><p>No name</p></card>",
        "<card name=\"a\"><p>Same name</p></card>",
        "<card name=\"b\"><p>Second?</p></card>",
        "</booldeck></form>"
    );
    let asked = card(page, None).expect("a card");
    let properties = asked.schema["properties"].as_object().expect("properties");
    let mut keys: Vec<&str> = properties.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["c0", "c3"], "the card with no name and the second card of a name are not asked, and the control of a card is no question");
    assert_eq!(properties["c0"]["title"], "First?");
    assert_eq!(properties["c0"]["description"], "Legend\n\nInside", "a fieldset in a card is a plain block and its legend a line of text");
    assert_eq!(data_of(page, json!({"c0": "yes", "c3": "no", "c1": "yes", "c2": "yes"})), json!({"a": true, "b": false}), "the keys of cards that were not asked are nothing");
    // A deck of cards that cannot be asked has no card at all.
    assert!(card("<form><booldeck><card><p>No name</p></card></booldeck></form>", None).is_none());
}

#[test]
fn the_cards_of_every_deck_of_a_page_are_one_deck_and_a_card_inside_a_card_is_a_card_of_its_own() {
    let page = concat!(
        "<form><p>First deck</p><booldeck><card name=\"a\"><p>A?</p><card name=\"inner\"><p>Inner?</p></card></card></booldeck>",
        "<p>Between</p><booldeck><card name=\"b\"><p>B?</p></card></booldeck></form>"
    );
    let asked = card(page, None).expect("a card");
    assert_eq!(asked.message, "First deck\n\nBetween", "the words around the decks head the card, in the order of the page");
    let properties = &asked.schema["properties"];
    assert_eq!((properties["c0"]["title"].as_str(), properties["c1"]["title"].as_str(), properties["c2"]["title"].as_str()), (Some("A?"), Some("Inner?"), Some("B?")));
    assert!(properties["c0"].get("description").is_none(), "what a card inside a card says is no part of the card around it: {}", properties["c0"]);
    assert_eq!(data_of(page, json!({"c1": "yes", "c2": "no"})), json!({"inner": true, "b": false}));
}

#[test]
fn an_answer_that_is_not_one_of_the_two_sides_is_a_card_left_alone_and_the_names_come_from_the_page() {
    for content in [
        json!({"c0": "maybe", "c1": true}),
        json!({"c0": 1, "c1": null}),
        json!({"c0": ["yes"], "c1": {"yes": true}}),
        json!({"n_plus_one": true, "stale_badge": false}),
        json!({"c2": "yes", "c9": "no", "q0": "0"}),
    ] {
        assert_eq!(data_of(DECK, content.clone()), json!({}), "nothing was answered by {content}");
    }
}

#[test]
fn what_a_card_of_the_deck_says_is_never_longer_than_a_person_reads() {
    let long = "word ".repeat(5_000);
    let page = format!("<form><p>{long}</p><booldeck yes=\"{long}\" no=\"{long}\"><card name=\"a\"><p>{long}</p><p>{long}</p></card></booldeck></form>");
    let asked = card(&page, None).expect("a card");
    assert!(asked.message.chars().count() <= 400, "{}", asked.message.chars().count());
    let property = &asked.schema["properties"]["c0"];
    assert!(property["title"].as_str().expect("a question").chars().count() <= 400);
    assert!(property["description"].as_str().expect("a note").chars().count() <= 4_000);
    for side in sides(property) {
        assert!(side.chars().count() <= 300, "{}", side.chars().count());
    }
}

/// What the engine is asked of the person for the form that the bridge made of `html`: the bridge, which holds the form for omp, and the id of the request that asks it.
fn asked(talk: &mut Talk, html: &str) -> (OmpRpcBridge, Value) {
    let mut bridge = OmpRpcBridge::new();
    let frame = json!({"type": "extension_ui_request", "id": "f1", "method": "form", "html": html, "timeout": 120000}).to_string();
    let (_, told) = bridge.from_rpc(&frame);
    let (id, params) = told
        .iter()
        .find_map(|message| match message {
            Message::Request { id, method, params } if method == "elicitation/create" => Some((id.clone(), params.clone())),
            _ => None,
        })
        .expect("a card was asked of the engine");
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": params}));
    (bridge, id)
}

/// The card that the person is shown last in what was told: its ask number and its question.
fn card_in(told: &[chat::Event]) -> Option<(u64, String)> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Ask { id, title, .. } => Some((*id, title.clone())),
        _ => None,
    })
}

/// The answer that the engine sent for the form, if it has.
fn answer_of(talk: &Talk, id: &Value) -> Option<Value> {
    talk.sent.iter().rev().find(|sent| sent["id"] == *id && sent.get("result").is_some()).cloned()
}

#[test]
fn a_deck_is_asked_one_card_after_another_and_omp_is_sent_a_boolean_for_each_card_that_was_answered() {
    let mut talk = thread();
    let (mut bridge, id) = asked(&mut talk, DECK);
    let (ask, title) = card_in(&talk.heard()).expect("the first card");
    assert_eq!(title, "N+1 queries in /orders");
    // The first side is the yes: `Fix`.
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    let (ask, title) = card_in(&talk.heard()).expect("the second card");
    assert_eq!(title, "Badge count lags after logout", "the deck goes on to its next card");
    assert!(answer_of(&talk, &id).is_none(), "the deck is still open after its first card");
    // A card that is left alone is a card that is skipped, and the deck is sent as it stands.
    talk.says(chat::Input::Answer { ask, choice: None });
    let answer = answer_of(&talk, &id).expect("the deck is answered with its last card");
    assert_eq!((answer["result"]["action"].as_str(), &answer["result"]["content"]), (Some("accept"), &json!({"c0": "yes"})), "{answer}");
    let (to_omp, _) = bridge.from_engine(&answer.to_string());
    let sent: Vec<Value> = to_omp.iter().map(|line| serde_json::from_str(line).expect("a line of JSON")).collect();
    assert_eq!(sent, [json!({"type": "extension_ui_response", "id": "f1", "data": {"n_plus_one": true}})], "omp is sent one boolean and no key for the card that was skipped");
    assert!(talk.asks_is_empty());
}
