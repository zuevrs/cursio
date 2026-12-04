//! What the Thread of an agent that the person asked for as a tab (`agent start --tab`) does not say: that it is a helper. Its first prompt carries the mark of its
//! starter, saying `as a tab` (`control::tagged_for_tab`), so the Thread has no `Helper of` line and no brief card for it, no answer of it ends with `Delivered to`, and the
//! prompt is drawn under the head that names the agent that wrote it, as a later prompt of an agent is. A helper's Thread is what `helper_intro.rs` of these tests holds.

use crate::chat::{How, Item};
use crate::chat_ui::helper_intro::{delivered_to, manager_of, opens};

fn from_starter_as_a_tab(text: &str) -> Item {
    Item::User { text: crate::control::tagged_for_tab(text, Some(2), Some("Claude Code")), queued: false, files: Vec::new() }
}

fn from_agent(text: &str) -> Item {
    Item::User { text: crate::control::tagged(text, Some(2), Some("Claude Code")), queued: false, files: Vec::new() }
}

fn person(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn footer(how: How) -> Item {
    Item::Footer { how, words: String::new(), secs: 3 }
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

#[test]
fn a_thread_that_began_on_the_prompt_of_its_starter_as_a_tab_has_no_manager() {
    let items = [from_starter_as_a_tab("Read the parser"), said("Done."), footer(How::Fine)];
    assert_eq!(manager_of(&items), None, "no `Helper of` line");
    assert!(!opens(&items, 0), "no brief card: the prompt is drawn as a prompt");
    assert_eq!(delivered_to(&items, 2), None, "no `Delivered to` at the end of its answer");
    // The same words as a helper's: the Thread is a helper's.
    let helper = [from_agent("Read the parser"), said("Done."), footer(How::Fine)];
    assert_eq!(manager_of(&helper), Some((0, "Claude Code".to_string())));
    assert_eq!(delivered_to(&helper, 2), Some("Claude Code".to_string()));
}

#[test]
fn what_the_starter_asks_later_does_not_make_a_tab_a_helper() {
    // A later prompt of the starter (`agent prompt`) carries the plain mark; the Thread began as a tab and stays one.
    let items = [from_starter_as_a_tab("Read the parser"), said("Done."), footer(How::Fine), from_agent("And the lexer"), said("Done."), footer(How::Fine)];
    assert_eq!(manager_of(&items), None);
    assert!(!opens(&items, 3));
    assert_eq!(delivered_to(&items, 2), None);
    assert_eq!(delivered_to(&items, 5), None, "the Thread of a tab says nothing of delivery, whoever asked the turn");
}

#[test]
fn a_thread_that_a_person_began_is_unchanged_by_it() {
    let items = [person("Fix the parser"), said("Done."), footer(How::Fine), from_agent("Now the tests"), said("Done."), footer(How::Fine)];
    assert_eq!(manager_of(&items), None);
    assert_eq!(delivered_to(&items, 5), Some("Claude Code".to_string()), "an answer to a prompt of an agent is still delivered to that agent");
}
