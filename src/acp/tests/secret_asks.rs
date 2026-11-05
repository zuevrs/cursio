//! An agent asks for a secret through its own question (`elicitation/create`: a token, a password, a code to sign in with), and the value that the
//! person types goes to the agent and nowhere else (`build151_running_tray_and_secret_card`, t2, b871). The hostile test is one distinctive string
//! that is searched for in every place that this side of the program can reach: what the window is told (now, and again to a window that comes
//! later), the Thread's rows as the window builds them, its find and its describe, the hand-off text, the screen of the pane and what the rail is
//! told. The agent's own reply is the one place that has it.

use super::*;
use crate::chat::{ChatLog, Event, Input, Item, KEPT_PRIVATE};
use crate::handoff::{Brief, Origin, View};

/// A value that nothing else in a Thread looks like.
const SECRET: &str = "ghp_Zq9XkLm2NvB7rT4wYd8sPa3UeCh6JfG1oI5";

/// What an agent sends to ask for one line of text.
fn asks_for(id: u64, message: &str, field: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "message": message,
        "requestedSchema": {"type": "object", "properties": {"value": field}},
    }})
}

fn a_window_talk() -> Talk {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk
}

/// What the window was told of the card that asks, when it is a secret.
fn shape_of(told: &[Event]) -> chat::Shape {
    told.iter()
        .rev()
        .find_map(|event| match event {
            Event::Ask { shape, .. } => Some(shape.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a question in {told:?}"))
}

/// Every six letters that run together in `SECRET`: a copy that is cut short, or drawn in pieces, still holds one of them.
fn pieces() -> Vec<&'static str> {
    (0..=SECRET.len() - 6).map(|at| &SECRET[at..at + 6]).collect()
}

fn holds_none_of_it(text: &str) -> bool {
    !text.contains(SECRET) && pieces().iter().all(|piece| !text.contains(piece))
}

#[test]
fn a_secret_typed_in_the_card_reaches_the_agent_and_leaves_no_copy_in_anything_the_window_keeps() {
    let mut talk = a_window_talk();
    let mut told = talk.heard();
    talk.hears(asks_for(80, "Enter your GitHub token", json!({"type": "string"})));
    told.extend(talk.heard());
    let shape = shape_of(&told);
    assert!(shape.secret, "the card is told that it asks for a secret: {shape:?}");
    assert!(shape.free.is_some(), "and it is a line to write");
    let (ask, ..) = ask_of(&told);
    talk.says(Input::Reply { ask, text: SECRET.into() });
    told.extend(talk.heard());

    // The agent has it, once, as the value of the field.
    let reply = talk.sent.last().unwrap();
    assert_eq!((reply["id"].as_u64(), &reply["result"]), (Some(80), &json!({"action": "accept", "content": {"value": SECRET}})));
    assert_eq!(talk.sent.iter().filter(|line| line.to_string().contains(SECRET)).count(), 1, "one line to the agent holds it");

    // The line that stays says that it was given, and not what.
    assert!(told.iter().any(|event| matches!(event, Event::Answered { label: Some(label), ok: true, .. } if label == KEPT_PRIVATE)), "{told:?}");

    // Nothing that the window is told holds it, and nothing that a window that comes later is told.
    talk.says(Input::Resend);
    let late = talk.heard();
    for (when, events) in [("told as it went", &told), ("told again to a window that comes later", &late)] {
        for event in events {
            let json = serde_json::to_string(event).unwrap();
            assert!(holds_none_of_it(&json), "{when}: {json}");
        }
    }

    // Nothing that a window builds of what it was told holds it: the rows, what the harness describes of them, the words that find reads, the
    // hand-off to another agent.
    for (when, events) in [("the window that was there", &told), ("the window that came later", &late)] {
        let mut log = ChatLog::default();
        for event in events {
            log.apply(event.clone());
        }
        let line = log.items.iter().find_map(|item| match item {
            Item::Ask(ask) => ask.answer.as_ref().and_then(|answer| answer.label.clone()),
            _ => None,
        });
        assert_eq!(line.as_deref(), Some(KEPT_PRIVATE), "{when}: the row that stays says that it was answered in private");
        assert!(holds_none_of_it(&format!("{:?}", log.items)), "{when}: the rows");
        assert!(holds_none_of_it(&log.describe().join("\n")), "{when}: what the harness describes");
        let brief = Brief::from(&View { origin: Origin::default(), items: &log.items, changed: &[] });
        assert!(holds_none_of_it(&brief.to_markdown(100_000)), "{when}: the hand-off to another agent");
    }

    // The screen of the pane, and what the rail is told.
    assert!(holds_none_of_it(&talk.screen), "the screen of the pane: {}", talk.plain());
    assert!(holds_none_of_it(&format!("{:?}", talk.told)), "what the rail is told");
    assert!(talk.plain().contains(KEPT_PRIVATE), "the screen says that it was given: {}", talk.plain());
}

#[test]
fn a_secret_typed_at_the_screen_is_drawn_as_dots_and_never_as_letters() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(asks_for(81, "Enter your GitHub token", json!({"type": "string"})));
    talk.types(SECRET.as_bytes());
    assert!(holds_none_of_it(&talk.screen), "what was typed is not echoed: {}", talk.plain());
    assert!(talk.screen.contains("\u{2022}"), "a dot stands for each letter: {}", talk.plain());
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "nothing is answered before Return");
    talk.types(b"\r");
    let reply = talk.sent.last().unwrap();
    assert_eq!((reply["id"].as_u64(), &reply["result"]), (Some(81), &json!({"action": "accept", "content": {"value": SECRET}})));
    assert!(holds_none_of_it(&talk.screen), "the line that is left of it: {}", talk.plain());
    assert!(talk.plain().contains(KEPT_PRIVATE), "{}", talk.plain());
}

#[test]
fn a_paste_into_the_screen_of_a_secret_is_answered_and_left_no_copy_either() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(asks_for(82, "Enter your GitHub token", json!({"type": "string"})));
    talk.ev(Ev::Key(Key::Paste(SECRET.to_string())));
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"value": SECRET}}));
    assert!(holds_none_of_it(&talk.screen), "{}", talk.plain());
}

#[test]
fn the_agents_flag_and_the_words_of_the_question_say_secret_and_a_plain_line_is_asked_as_it_was() {
    for (field, message, secret) in [
        (json!({"type": "string", "title": "Value", "writeOnly": true}), "A value, please", true),
        (json!({"type": "string", "title": "Value", "format": "password"}), "A value, please", true),
        (json!({"type": "string", "title": "Enter the verification code"}), "Sign in", true),
        (json!({"type": "string"}), "Enter your GitHub token", true),
        (json!({"type": "string", "title": "Commit message"}), "What did you change?", false),
        (json!({"type": "string", "title": "Paste the code you want reviewed"}), "Review", false),
        (json!({"type": "string", "title": "Token style", "enum": ["a", "b"]}), "Pick", false),
    ] {
        let mut talk = a_window_talk();
        talk.heard();
        talk.hears(asks_for(83, message, field.clone()));
        let told = talk.heard();
        assert_eq!(shape_of(&told).secret, secret, "{field} / {message}");
    }
}

#[test]
fn a_default_that_the_agent_offers_for_a_secret_is_neither_drawn_nor_sent_as_if_it_were_typed() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(asks_for(84, "Enter your password", json!({"type": "string", "default": "hunter2-default"})));
    assert!(!talk.plain().contains("hunter2-default"), "{}", talk.plain());
    talk.types(b"\r");
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "a line with nothing typed is no answer");
    assert!(!talk.asks_is_empty(), "it is asked again");
}

#[test]
fn of_a_form_of_two_fields_only_the_secret_one_is_kept_private() {
    let mut talk = a_window_talk();
    let mut told = talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 85, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "message": "Set up the account",
        "requestedSchema": {"type": "object", "properties": {
            "a_token": {"type": "string", "title": "Access token"},
            "b_name": {"type": "string", "title": "Display name"},
        }},
    }}));
    told.extend(talk.heard());
    assert!(shape_of(&told).secret, "the token is asked first");
    let (first, ..) = ask_of(&told);
    talk.says(Input::Reply { ask: first, text: SECRET.into() });
    let after_the_first = talk.heard();
    assert!(!shape_of(&after_the_first).secret, "the name that comes next is a plain line");
    let (second, ..) = ask_of(&after_the_first);
    talk.says(Input::Reply { ask: second, text: "Ada".into() });
    let after_the_second = talk.heard();
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"a_token": SECRET, "b_name": "Ada"}}));
    let labels: Vec<&str> = after_the_first
        .iter()
        .chain(&after_the_second)
        .filter_map(|event| match event {
            Event::Answered { label: Some(label), .. } => Some(label.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(labels, [KEPT_PRIVATE, "Ada"]);
    for event in told.iter().chain(&after_the_first).chain(&after_the_second) {
        assert!(holds_none_of_it(&serde_json::to_string(event).unwrap()), "{event:?}");
    }
    assert!(holds_none_of_it(&talk.screen), "{}", talk.plain());
}

#[test]
fn a_line_that_is_not_to_be_seen_is_a_dot_for_each_letter_and_slides_under_the_cursor() {
    let mut line = crate::ttyio::Line::default();
    for ch in "abcdefghij".chars() {
        line.apply(&Key::Char(ch));
    }
    assert_eq!(line.dots(40), ("\u{2022}".repeat(10), 10));
    let (shown, column) = line.dots(8);
    assert_eq!((shown.chars().count(), column), (7, 7), "a line longer than the room slides under the cursor");
    assert!(shown.chars().all(|ch| ch == '\u{2022}'), "{shown}");
    line.apply(&Key::Home);
    assert_eq!(line.dots(8), ("\u{2022}".repeat(7), 0));
    assert_eq!(crate::ttyio::Line::default().dots(8), (String::new(), 0));
}
