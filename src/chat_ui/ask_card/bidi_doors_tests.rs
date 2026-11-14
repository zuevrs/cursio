//! What an agent asks is what a person decides on, so the card shows it as it is read from the left: no character that turns a line round
//! (`wire::is_turning`, CVE-2021-42574) stands in a text of the card, the line that is left after it, or what the card's buttons say. An agent
//! that writes `echo ok` followed by an override and the reversed text of another command gets a card that reads as the first and runs as both.

use super::*;
use crate::chat::{Ask, AskKind};

/// The characters that turn a line round, one of each kind: the embeddings, the overrides and the isolates, and the ends of them.
const TURNS: [char; 9] =
    ['\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'];

/// A text with all of them in it, one before each word and one at the end; without them it is `plain` again.
fn turned(plain: &str) -> String {
    let words: Vec<String> = plain.split(' ').enumerate().map(|(at, word)| format!("{}{word}", TURNS[at % TURNS.len()])).collect();
    format!("{}{}", words.join(" "), TURNS[TURNS.len() - 1])
}

fn turning(text: &str) -> bool {
    text.chars().any(crate::wire::is_turning)
}

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

/// Every text that a card shows, as a list: what a person could read of what the agent wrote.
fn texts_of(spec: &Spec) -> Vec<&str> {
    let mut texts: Vec<&str> = vec![spec.question.as_str()];
    texts.extend(spec.badge.as_deref());
    texts.extend(spec.title.as_deref());
    texts.extend(spec.notes.iter().map(String::as_str));
    texts.extend(spec.other.as_deref());
    for detail in &spec.code {
        if let Detail::Output(text) | Detail::File(text) | Detail::Added(text) | Detail::Removed(text) | Detail::Same(text) = detail {
            texts.push(text);
        }
    }
    for row in &spec.rows {
        texts.push(&row.label);
        texts.extend(row.note.as_deref());
    }
    if let Foot::Permit { allow, reject, always } = &spec.foot {
        texts.push(&allow.label);
        texts.extend(reject.iter().map(|verb| verb.label.as_str()));
        texts.extend(always.iter().map(|always| always.scope.as_str()));
        texts.extend(always.iter().filter_map(|always| always.covers.as_deref()));
    }
    texts
}

#[test]
fn the_question_of_a_permission_is_asked_without_what_turns_a_line_round() {
    let command = turned("echo ok && rm -rf ~");
    assert!(turning(&command));
    for title in [String::new(), "a tool call".to_string(), command.clone(), format!("Run {command}")] {
        let said = permission_question("execute", &title, Some(&command));
        assert!(!turning(&said) && said.contains("echo ok && rm -rf ~"), "a call titled {title:?} is asked as {said:?}");
    }
    assert_eq!(permission_question("execute", "a tool call", Some(&command)), "Run `echo ok && rm -rf ~`?");
    assert_eq!(permission_question("edit", &turned("Edit src main.rs"), None), "Edit src main.rs?");
}

#[test]
fn every_text_of_a_card_is_without_what_turns_a_line_round_whatever_the_agent_asked() {
    let ask = |what, title: &str, details: Vec<Detail>, offers: Vec<String>| Ask {
        id: 7,
        what,
        title: title.to_string(),
        details,
        offers,
        shape: chat::Shape {
            head: Some(turned("Goal here")),
            notes: vec![turned("what it means"), turned("and this")],
            free: Some(turned("Other type your own")),
            ways: strings(&["allow_once", "allow_always", "reject_once"]),
            ..chat::Shape::default()
        },
        answer: None,
    };
    let details = || {
        vec![
            Detail::Output(format!("$ {}", turned("echo ok && rm -rf ~"))),
            Detail::File(turned("src main.rs")),
            Detail::Added(turned("a line that was added")),
            Detail::Removed(turned("a line that was taken")),
            Detail::Same(turned("a line that stays")),
            Detail::Exit(1),
        ]
    };
    let command = turned("echo ok && rm -rf ~");
    let asks = [
        ask(AskKind::Permission, &command, details(), vec![turned("Allow once"), turned("Always allow"), turned("Reject")]),
        // The select of an extension and a permission that cannot be told as buttons: the card is a list.
        ask(AskKind::Permission, &format!("{}\n\n{}", turned("Which one"), turned("it is asked of you")), Vec::new(), strings(&["a", "b"])),
        ask(AskKind::Plan, &format!("{}\n\n{}", turned("The plan"), turned("and its steps")), details(), vec![turned("Accept"), turned("Not now")]),
        ask(AskKind::Question, &format!("{}\n\n{}", turned("Which of them"), turned("the second paragraph")), details(), vec![turned("First"), turned("Second")]),
    ];
    for (at, ask) in asks.iter().enumerate() {
        let spec = spec_of(ask, "execute", Some(turned("Subagent a")), Some(Always { scope: turned("every call of git"), offer: Some(1), covers: Some(turned("calls of git")) }));
        let texts = texts_of(&spec);
        assert!(texts.len() > 3, "the ask {at} has its texts: {texts:?}");
        for text in texts {
            assert!(!turning(text), "the ask {at}: {text:?} is drawn with what turns a line round");
        }
        let line = line_question(ask, "execute");
        assert!(!turning(&line), "the ask {at}: the line that is left says {line:?}");
    }
}

#[test]
fn what_has_nothing_to_turn_is_asked_to_the_byte_as_it_was() {
    let ask = Ask {
        id: 7,
        what: AskKind::Permission,
        title: "ls -la \u{442}\u{435}\u{441}\u{442} \u{1f600}".to_string(),
        details: vec![Detail::Output("$ ls -la \u{442}\u{435}\u{441}\u{442} \u{1f600}".to_string())],
        offers: strings(&["Allow once", "Reject"]),
        shape: chat::Shape::default(),
        answer: None,
    };
    let spec = spec_of(&ask, "execute", None, None);
    // Mended to the NEW fact (fix182 t3, b718): the block has the command, so the question over it no longer says it again. It was
    // `Run `ls -la ...`?`; the command is in the block to the byte, and the line that is left after the answer, which has no block, says it.
    assert_eq!(spec.question, "Run this command?");
    assert_eq!(spec.code, vec![Detail::Output("$ ls -la \u{442}\u{435}\u{441}\u{442} \u{1f600}".to_string())]);
    assert_eq!(line_question(&ask, "execute"), "Run `ls -la \u{442}\u{435}\u{441}\u{442} \u{1f600}`?");
}

#[test]
fn the_line_that_is_left_of_an_answer_says_what_was_chosen_without_what_turns_a_line_round() {
    let label = turned("Yes run it now");
    let ask = |what, shape: chat::Shape| Ask {
        id: 7,
        what,
        title: "Which one".to_string(),
        details: Vec::new(),
        offers: vec![label.clone(), "No".to_string()],
        shape,
        answer: None,
    };
    let chosen = chat::Answer { label: Some(label.clone()), ok: true };
    // A question: what was chosen is the label that the agent wrote, and the line says it as it is read.
    let said = answer_words(&ask(AskKind::Question, chat::Shape::default()), &chosen);
    assert!(!turning(&said), "the line for a question says {said:?}");
    assert_eq!(said, "Yes run it now");
    // The select of an extension is a permission with a head, and says what was chosen as it was written, so it takes the same way.
    let select = ask(AskKind::Permission, chat::Shape { head: Some("Which".to_string()), ways: strings(&["allow_once", "reject_once"]), ..chat::Shape::default() });
    let said = answer_words(&select, &chosen);
    assert!(!turning(&said), "the line for a select says {said:?}");
    assert_eq!(said, "Yes run it now");
    // What has nothing to turn is the same text, and what Cursio words itself is untouched.
    let plain = chat::Answer { label: Some("Yes run it now".to_string()), ok: true };
    assert_eq!(answer_words(&ask(AskKind::Question, chat::Shape::default()), &plain), "Yes run it now");
    assert_eq!(answer_words(&ask(AskKind::Question, chat::Shape::default()), &chat::Answer { label: None, ok: false }), "Not answered");
}
