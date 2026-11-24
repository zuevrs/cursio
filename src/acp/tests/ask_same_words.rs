//! An ask is known by what it IS, and not by what it says (b4022). A window that heard an ask answered takes what the program says of an ask of that number, in the same words, as the same
//! ask told again (`Ask::is_told_again`: a late window, a replay). That is wrong for a program that was run again: it counts from 1 and may ask the very thing that was asked before ("Run
//! it?"), and the window that heard neither `Over` nor `Reset` took it for the old ask and showed no card, for an agent that waits for the answer.
use super::*;

fn permission(id: u64, title: &str) -> chat::Event {
    chat::Event::Ask { id, what: chat::AskKind::Permission, title: title.into(), details: Vec::new(), offers: vec!["Allow once".into(), "Reject".into()], shape: chat::Shape::default() }
}

fn hello(ready: bool) -> chat::Event {
    chat::Event::Hello { who: "Fake Agent".into(), cwd: "/work/project".into(), ready, session: None }
}

fn answered(id: u64) -> chat::Event {
    chat::Event::Answered { id, label: Some("Allow once".into()), ok: true }
}

/// The asks that the Thread of a window holds, in order: what each says and whether it was answered.
fn asks_held(window: &chat::ChatLog) -> Vec<(String, bool)> {
    window
        .items
        .iter()
        .filter_map(|item| match item {
            chat::Item::Ask(ask) => Some((ask.title.clone(), ask.answer.is_some())),
            _ => None,
        })
        .collect()
}

#[test]
fn an_ask_in_the_very_words_of_an_answered_one_is_a_new_ask_when_the_program_was_run_again_in_between() {
    let mut window = chat::ChatLog::default();
    for event in [hello(false), hello(true), permission(1, "Run it"), answered(1)] {
        window.apply(event);
    }
    assert!(window.asked().is_none());
    // The same program told it again, in the same words, after it was answered: it is the same ask, and it stays answered.
    window.apply(permission(1, "Run it"));
    assert_eq!(asks_held(&window), [("Run it".to_string(), true)], "told again in the same run: one ask");

    // The program is run again and counts from 1 (this window heard neither `Over` nor `Reset`): its first ask says the very words of the first one.
    for event in [hello(false), hello(true), permission(1, "Run it")] {
        window.apply(event);
    }
    assert!(window.asked().is_some(), "the new ask is asked: {:?}", asks_held(&window));
    assert_eq!(asks_held(&window), [("Run it".to_string(), true), ("Run it".to_string(), false)], "what was answered stays as it was");

    // The new ask is answered, and told again after that: it is the same ask, and it stays answered, as an ask of the run before did.
    window.apply(answered(1));
    window.apply(permission(1, "Run it"));
    assert!(window.asked().is_none());
    assert_eq!(asks_held(&window), [("Run it".to_string(), true), ("Run it".to_string(), true)]);
}
