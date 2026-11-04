//! Cursio's own question tool for an agent that cannot ask (fix188 t1, b757). What the door proves for dsh is `tool_ask`, `tool_hold` and `tool_cancel`
//! (a call is the ordinary card, its answer is the tool's result and never a line of the person's, a hold that ends keeps the same card, a Stop
//! takes it away); this file pins what a SECOND agent would need before its card says `lacks_question_tool` (Codex's is the first candidate): that two
//! Threads never share a door or a card, that the tool is listed exactly where the flags of a card say so and by no program, and that the words a
//! model reads for the tool send it to its own question tool first. None of it flips a card.

use super::tool_ask::{Thread, colour, the_ask, thread};
use super::tool_lists::listed_for;
use super::tools_door::knock;
use super::*;
use crate::vendors::{ToolsDoor, VendorId};
use std::time::Duration as Wait;

/// A second question, not the first's: its own rows, so that a card that went to the wrong Thread is known by them.
fn size() -> Value {
    json!({"questions": [{
        "id": "size", "header": "Size", "question": "Which size should the button be?",
        "options": [{"label": "Small", "description": "fits"}, {"label": "Large", "description": "roomy"}]
    }]})
}

/// How many cards a Thread's window was told of: its asks, not its words.
fn asks_in(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Ask { .. })).count()
}

#[test]
fn two_threads_have_two_doors_and_a_question_of_one_is_never_the_card_or_the_answer_of_the_other() {
    let (mut one, mut two) = (thread(), thread());
    one.at_work();
    two.at_work();
    assert_ne!(one.url, two.url, "a door for each Thread, each at a port of its own");
    assert_ne!(one.key, two.key, "and each with a key of its own");
    // The key of the one opens nothing of the other: the agent of one Thread cannot ask in the window of another.
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    assert_eq!(knock(&one.url, Some(&two.key), &list).0, 401);
    assert_eq!(knock(&two.url, Some(&one.key), &list).0, 401);
    // Both ask at once. Each window is told its own card, with its own rows, and the card of the other never.
    let (first, second) = (one.calls(colour()), two.calls(size()));
    let told_one = one.takes();
    let told_two = two.takes();
    let (ask_one, _, offers_one) = the_ask(&told_one);
    let (ask_two, _, offers_two) = the_ask(&told_two);
    assert_eq!(offers_one, ["Green: the calm one", "Red: the loud one"]);
    assert_eq!(offers_two, ["Small: fits", "Large: roomy"]);
    assert_eq!((asks_in(&told_one), asks_in(&told_two)), (1, 1), "{told_one:?} {told_two:?}");
    // The person answers the second Thread's card. Only the second call is answered, with the second Thread's rows.
    two.talk.says(chat::Input::Answer { ask: ask_two, choice: Some(1) });
    let (failed, said) = Thread::result_of(second);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "size", "selected": ["Large"]}]}));
    std::thread::sleep(crate::testkit::slack_for(Wait::from_millis(150)));
    assert!(!first.is_finished(), "the call of the first Thread went on waiting for its own person");
    assert!(one.talk.chat.iter().all(|event| !matches!(event, chat::Event::Answered { .. })), "{:?}", one.talk.chat);
    // And the other way round.
    one.talk.says(chat::Input::Answer { ask: ask_one, choice: Some(0) });
    let (failed, said) = Thread::result_of(first);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "colour", "selected": ["Green"]}]}));
    assert!(
        two.talk.chat.iter().filter(|event| matches!(event, chat::Event::Answered { .. })).count() == 1,
        "the second Thread was told of its own answer only: {:?}",
        two.talk.chat
    );
}

#[test]
fn a_stop_in_one_thread_takes_its_card_away_and_leaves_the_question_of_the_other_as_it_was() {
    let (mut one, mut two) = (thread(), thread());
    one.at_work();
    two.at_work();
    let (first, second) = (one.calls(colour()), two.calls(size()));
    let (ask_one, ..) = the_ask(&one.takes());
    let (ask_two, ..) = the_ask(&two.takes());
    one.talk.says(chat::Input::Cancel);
    let told_one = one.talk.heard();
    assert!(told_one.iter().any(|event| matches!(event, chat::Event::Answered { id, label: None, ok: false } if *id == ask_one)), "{told_one:?}");
    let (failed, said) = Thread::result_of(first);
    assert!(failed, "the call of the stopped Thread ends: {said}");
    // The other Thread was not told, and its call is still waiting for its card to be answered.
    std::thread::sleep(crate::testkit::slack_for(Wait::from_millis(150)));
    assert!(two.talk.heard().is_empty(), "nothing of the stop reached the other Thread: {:?}", two.talk.chat);
    assert!(!second.is_finished(), "the call of the other Thread goes on");
    two.talk.says(chat::Input::Answer { ask: ask_two, choice: Some(0) });
    let (failed, said) = Thread::result_of(second);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "size", "selected": ["Small"]}]}));
}

#[test]
fn the_question_tool_is_listed_exactly_where_a_cards_flags_say_so_and_never_by_a_program() {
    let mut where_it_is = Vec::new();
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let (names, server) = listed_for(card.key);
        let listed = names.iter().any(|name| name == crate::mcp::ask::NAME);
        let by_address = card.tools_door == ToolsDoor::Http && card.lacks_question_tool;
        assert_eq!(listed, by_address, "{}: the tool is listed where the card says an address and no question tool of its own: {names:?}", card.key);
        if card.tools_door == ToolsDoor::Stdio {
            // The program (`cursio mcp`) runs away from the Thread and has no one to ask: the agent that is given it is never given the tool,
            // whatever the agent said of an address and whatever it lacks.
            assert_ne!(server["type"], "http", "{}: a card that says `Stdio` is given the program", card.key);
            assert!(!listed, "{}: {names:?}", card.key);
        }
        // A card that lacks a question tool of its own and has no address to carry ours would leave its agent with none at all.
        assert!(!card.lacks_question_tool || card.tools_door == ToolsDoor::Http, "{}: `lacks_question_tool` needs `tools_door: Http`", card.key);
        if listed {
            where_it_is.push(card.key);
        }
    }
    // Which agents have it is named by the pin of `tool_lists`; this one says only that the two flags are what decides, so that a card that is
    // flipped changes that one pin and no other. dsh is the card that has had it from the first.
    assert!(where_it_is.contains(&"dsh"), "{where_it_is:?}");
}

#[test]
fn the_words_a_model_reads_for_the_tool_send_it_to_its_own_question_tool_first_and_to_ours_only_where_it_has_none() {
    let thread = thread();
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    let (status, body) = knock(&thread.url, Some(&thread.key), &list);
    assert_eq!(status, 200, "{body}");
    let said: Value = serde_json::from_str(&body).expect("JSON");
    let tools = said["result"]["tools"].as_array().expect("tools");
    let tool = tools.iter().find(|tool| tool["name"] == crate::mcp::ask::NAME).expect("the tool is listed by the door of dsh");
    let words = tool["description"].as_str().expect("a description");
    // The sentence is there, names the two tools that the agents which have one call it by, and says that this one is for the agent that has none.
    assert!(words.contains("question tool of your own"), "{words}");
    assert!(words.contains("only for when you have none"), "{words}");
    for own in ["AskUserQuestion", "request_user_input"] {
        assert!(words.contains(own), "{own}: {words}");
    }
    // It comes BEFORE the words that say when to use this tool, so that a model that stops reading early has read it.
    assert!(words.find("question tool of your own") < words.find("Use it when"), "{words}");
    // What the door lists is what the tool says of itself, whole: no second copy of the words.
    assert_eq!(tool["description"], crate::mcp::ask::listed()["description"]);
    // Plain words and short enough to be read: no door, no HTTP, no code of the person's reading in it.
    assert!(words.len() < 1_200, "{} letters", words.len());
    assert!(!words.to_lowercase().contains("http"), "{words}");
}
