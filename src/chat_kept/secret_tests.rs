//! A question that was answered in private (`build151` t2, b871) is no row of a file: what a Thread keeps above the agent's own session is the person's
//! messages, what the agent said and its notes, and a card is none of them. The hostile card below holds the value in every place of a card that could hold
//! one, and the file that is written has no sign of it, and no card at all.

use super::*;
use crate::chat::{Answer, Ask, AskKind, KEPT_PRIVATE, Shape};
use crate::testkit::scratch::Scratch;

/// A value that nothing else in a Thread looks like.
const SECRET: &str = "ghp_Zq9XkLm2NvB7rT4wYd8sPa3UeCh6JfG1oI5";

fn a_card(label: &str, hostile: bool) -> Item {
    let value = || hostile.then(|| SECRET.to_string());
    Item::Ask(Box::new(Ask {
        id: 7,
        what: AskKind::Question,
        title: format!("Enter your GitHub token{}", value().map(|value| format!(" ({value})")).unwrap_or_default()),
        details: Vec::new(),
        offers: value().into_iter().collect(),
        shape: Shape { free: Some("Type the answer".to_string()), secret: true, typed: value(), ..Shape::default() },
        answer: Some(Answer { label: Some(label.to_string()), ok: true }),
    }))
}

#[test]
fn a_card_that_was_answered_in_private_is_not_in_the_file_and_nor_is_a_copy_of_the_value() {
    let scratch = Scratch::new("kept-secret");
    let folder = scratch.create();
    let by = || "Claude Code".to_string();
    let kept = Kept {
        title: None,
        pointer: None,
        stale: None, carried: Vec::new(),
        rows: vec![
            (Item::User { text: "push it when the token is in".into(), queued: false, files: Vec::new() }, by()),
            (a_card(KEPT_PRIVATE, false), by()),
            (a_card(SECRET, true), by()),
            (Item::Said("Pushed.".into()), by()),
        ],
    };
    save_in(folder, "private-1", &kept, MOST_FILES).unwrap();
    let text = std::fs::read_to_string(folder.join("private-1.json")).unwrap();
    for at in 0..=SECRET.len() - 6 {
        assert!(!text.contains(&SECRET[at..at + 6]), "no piece of the value is in the file");
    }
    assert!(!text.contains(KEPT_PRIVATE) && !text.contains("GitHub token"), "a card is no row of a file at all: {text}");
    let back = load_in(folder, "private-1").expect("the rest is kept");
    assert_eq!(back.rows.len(), 2, "the person's message and the agent's words stay, and the two cards do not: {:?}", back.rows);
}
