//! What the Thread says of a form or a link that the agent asked for and Cursio could not read (build88 h5): one quiet line that says it was asked, how
//! it began and that it was declined, in place of nothing. The agent was told `decline` as it ever was.

use super::*;

/// A form with nothing in it to ask: `form_of` cannot read it.
fn unreadable_form(id: u64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "message": message, "requestedSchema": {"type": "object", "properties": {}},
    }})
}

fn link(id: u64, message: &str, url: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "url", "elicitationId": "e-1", "message": message, "url": url,
    }})
}

fn note_of(told: &[chat::Event]) -> String {
    let notes: Vec<&String> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad: false } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(notes.len(), 1, "ONE quiet line: {told:?}");
    notes[0].clone()
}

fn thread() -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

#[test]
fn a_form_that_cannot_be_read_is_declined_and_the_thread_says_what_it_began_with() {
    let mut talk = thread();
    talk.hears(unreadable_form(80, "Which deployment target should the release go to?"));
    let answer = talk.sent.last().unwrap();
    assert_eq!((&answer["id"], &answer["result"]), (&json!(80), &json!({"action": "decline"})));
    let note = note_of(&talk.heard());
    assert_eq!(note, "the agent asked a question that Cursio could not read: \u{201c}Which deployment target should the release go to?\u{201d}");
    // The screen of a Terminal has the same words on ONE line, cut at its width.
    assert!(talk.plain().contains("not answered: the agent asked a question that Cursio could not read"), "{}", talk.plain());
    assert!(talk.asks_is_empty());
}

#[test]
fn what_it_began_with_is_one_line_cut_whole_at_120_letters_and_a_form_with_no_words_is_told_without_them() {
    let mut talk = thread();
    // Lines are joined; a family of emoji at the end of the quote is not cut in its middle.
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    talk.hears(unreadable_form(81, &format!("first line\n\n  second   line {}{family}tail", "x".repeat(100))));
    let note = note_of(&talk.heard());
    let quoted = note.split('\u{201c}').nth(1).and_then(|rest| rest.strip_suffix('\u{201d}')).expect("a quote");
    let quoted = quoted.strip_suffix('\u{2026}').expect("a cut quote ends with an ellipsis");
    assert!(quoted.starts_with("first line second line xxx"), "{quoted}");
    assert!(quoted.chars().count() <= 120, "{}", quoted.chars().count());
    assert!(!quoted.contains('\u{200d}') && !quoted.contains('\n'), "{quoted:?}");
    // No words: the sentence alone.
    talk.hears(json!({"jsonrpc": "2.0", "id": 82, "method": "elicitation/create", "params": {"requestedSchema": {"type": "object"}}}));
    assert_eq!(note_of(&talk.heard()), "the agent asked a question that Cursio could not read");
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "decline"}));
}

#[test]
fn a_mode_that_is_not_a_form_is_declined_with_the_same_line() {
    let mut talk = thread();
    talk.hears(json!({"jsonrpc": "2.0", "id": 83, "method": "elicitation/create", "params": {"mode": "voice", "message": "Say your name"}}));
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "decline"}));
    assert_eq!(note_of(&talk.heard()), "the agent asked a question that Cursio could not read: \u{201c}Say your name\u{201d}");
}

#[test]
fn a_link_that_is_no_plain_web_link_is_declined_with_the_same_words_and_the_address_is_not_repeated() {
    let mut talk = thread();
    talk.hears(link(84, "Sign in to continue", "javascript:alert(document.cookie)"));
    let answer = talk.sent.last().unwrap();
    assert_eq!((&answer["id"], &answer["result"]), (&json!(84), &json!({"action": "decline"})));
    let note = note_of(&talk.heard());
    assert_eq!(note, "the agent asked a question that Cursio could not read (an address that is not a plain web link): \u{201c}Sign in to continue\u{201d}");
    assert!(talk.plain().contains("not answered: the agent asked a question that Cursio could not read"), "{}", talk.plain());
    // What was a stranger's address is not put on the screen again.
    assert!(!talk.plain().contains("javascript") && !note.contains("document.cookie"), "{}", talk.plain());
    assert!(talk.asks_is_empty());
}

#[test]
fn a_link_and_a_form_that_can_be_read_say_nothing_of_the_kind() {
    let mut talk = thread();
    talk.hears(link(85, "Sign in", "https://example.com/login"));
    let told = talk.heard();
    assert!(told.iter().all(|event| !matches!(event, chat::Event::Note { .. })), "{told:?}");
    assert!(!talk.plain().contains("could not read"), "{}", talk.plain());
}
