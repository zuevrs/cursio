//! A prompt that another agent sent has its mark in front of its words (`control::tagged`). Where its words are read outside the rows of the Thread, the mark is no part of them: the name that a
//! saved Thread is given, and the document that a Thread is exported as, which names the sender as the head over the row does.

use super::export::thread_markdown;
use super::thread_file::read;
use super::*;

const SENT: &str = "[cursio: from pane 3 (lead)] review the parser";

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

#[test]
fn a_saved_thread_that_begins_with_a_prompt_from_another_agent_is_named_by_what_it_asked() {
    let file = format!(r#"{{"kind":"cursio-thread","version":1,"agent":"Alpha","entries":[{{"type":"you","text":"{SENT}"}},{{"type":"said","text":"on it"}}]}}"#);
    let thread = read(&file).expect("a Thread");
    assert_eq!(thread.title, "review the parser", "the mark is not a name");
}

#[test]
fn the_document_of_a_thread_names_the_agent_that_sent_a_prompt_and_leaves_its_mark_out() {
    let nameless = "[cursio: from pane 4] and the lexer";
    let items = vec![user("how do I build it"), Item::Said("Run it.".into()), user(SENT), user(nameless), Item::Said("Done.".into())];
    let said = thread_markdown("Claude Code", &items);
    assert!(!said.contains("[cursio"), "the mark is not a word of the document: {said}");
    assert!(said.contains("review the parser") && said.contains("and the lexer"), "the words are: {said}");
    let lead = crate::control::untagged(SENT).expect("a sender").called();
    let other = crate::control::untagged(nameless).expect("a sender").called();
    let heads: Vec<String> = said.lines().filter(|line| line.starts_with("## ")).map(str::to_string).collect();
    let expected: Vec<String> = ["You", "Claude Code", lead.as_str(), other.as_str(), "Claude Code"].iter().map(|who| format!("## {who}")).collect();
    assert_eq!(heads, expected, "each sender has its own head, as the head over its row says it");
}
