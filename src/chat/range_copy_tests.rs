//! A run of messages that is picked to be copied (`range_copy`): the ends are found again by their names while the Thread changes around them, a range whose end is gone is no range, and what is
//! to be copied is the document of exactly the rows between the ends. Pure: no window, no agent, no clipboard.

use super::range_copy::{made, places, shown, End, Gone, Places, MOST_SHOWN};
use super::{Item, Rows, Tool, ToolState};

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn queued(text: &str) -> Item {
    Item::User { text: text.into(), queued: true, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn tool(title: &str) -> Item {
    Item::Tool(Tool { id: title.into(), title: title.into(), kind: "execute".into(), state: ToolState::Done, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

/// A Thread of two turns: his question (0), what the agent did (1, 2) and said (3), his second question (4) and the answer that is being written (5), and a message of his that waits (6).
fn thread() -> Rows {
    Rows::new(vec![user("How do I build it?"), tool("ls"), tool("cargo build"), said("Run cargo build."), user("And test it?"), said("Run cargo te"), queued("Then ship it")])
}

fn end(rows: &Rows, at: usize) -> End {
    End::of(rows, at).unwrap_or_else(|| panic!("the row {at} is a message"))
}

#[test]
fn only_a_message_can_be_an_end_and_its_first_words_say_which() {
    let rows = Rows::new(vec![
        user("   \n  First line of it \nsecond line"),
        tool("ls"),
        Item::Thought("hm".into()),
        said(&format!("{}\n", "x".repeat(200))),
        Item::User { text: String::new(), queued: false, files: vec!["/w/a.png".into(), "/w/b.png".into()] },
        said("  "),
    ]);
    assert_eq!(end(&rows, 0).words(), "First line of it");
    assert!(End::of(&rows, 1).is_none() && End::of(&rows, 2).is_none(), "what the agent did is no message");
    assert!(End::of(&rows, 5).is_none() && End::of(&rows, 6).is_none(), "an answer of blanks, and a place that is not there");
    let long = end(&rows, 3);
    assert_eq!(long.words().chars().count(), 61, "sixty letters and the ellipsis that says it was cut");
    assert!(long.words().ends_with('\u{2026}'));
    assert_eq!(end(&rows, 4).words(), "2 attached files", "a message of files alone says so");
}

#[test]
fn the_words_of_an_end_are_cut_between_graphemes() {
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    let rows = Rows::new(vec![user(&family.repeat(90))]);
    let words = end(&rows, 0).words().to_string();
    assert!(words.ends_with('\u{2026}'));
    let kept = words.trim_end_matches('\u{2026}');
    assert_eq!(kept, family.repeat(60), "sixty whole families, none in part");
}

#[test]
fn the_ends_are_found_again_where_they_stand_when_rows_come_in_before_them() {
    let mut rows = thread();
    let (from, to) = (end(&rows, 0), end(&rows, 4));
    assert_eq!(places(&rows, &from, &to), Ok(Places { first: 0, last: 4 }));
    // What the Thread does as the agent writes: new rows go in before the messages of the person that wait, and the first of them is cut off from the Thread's head by a row that went in there.
    rows.insert(0, Item::Note { text: "a note at the head".into(), bad: false });
    rows.insert(6, tool("cargo test"));
    assert_eq!(places(&rows, &from, &to), Ok(Places { first: 1, last: 5 }), "the same two messages, by their names");
    assert_eq!(rows[1], user("How do I build it?"));
    assert_eq!(rows[5], user("And test it?"));
}

#[test]
fn the_ends_may_be_picked_in_either_order_and_make_the_same_range() {
    let rows = thread();
    let (low, high) = (end(&rows, 0), end(&rows, 5));
    let forward = made("Claude Code", &rows, &low, &high, None).expect("a range");
    let backward = made("Claude Code", &rows, &high, &low, None).expect("the same range");
    assert_eq!(forward, backward);
    assert_eq!(forward.places, Places { first: 0, last: 5 });
    assert_eq!(forward.messages, 4, "his two questions and the two answers of the agent; the tools are not messages");
}

#[test]
fn one_message_is_a_range_of_one() {
    let rows = thread();
    let one = end(&rows, 4);
    let range = made("Claude Code", &rows, &one, &one, None).expect("a range of one");
    assert_eq!(range.places, Places { first: 4, last: 4 });
    assert_eq!(range.messages, 1);
    assert_eq!(range.markdown, "# Thread with Claude Code (excerpt)\n\n## You\n\nAnd test it?\n");
    assert_eq!(range.lines, 5);
    assert!(!range.writing);
}

#[test]
fn a_range_with_an_end_that_is_gone_is_no_range_and_makes_nothing() {
    // A message of the person that waited was taken back.
    let mut rows = thread();
    let (from, to) = (end(&rows, 0), end(&rows, 6));
    assert_eq!(made("Codex", &rows, &from, &to, None).map(|range| range.messages), Ok(5));
    let _ = rows.remove(6);
    assert_eq!(places(&rows, &from, &to), Err(Gone));
    assert_eq!(made("Codex", &rows, &from, &to, None), Err(Gone));
    assert_eq!(made("Codex", &rows, &to, &from, None), Err(Gone), "in either order");
    // Another message that comes where it stood is another message.
    rows.push(queued("Then ship it"));
    assert_eq!(places(&rows, &from, &to), Err(Gone), "the same words are not the same message");

    // The Thread was cut back to before an end.
    let mut rows = thread();
    let (from, to) = (end(&rows, 0), end(&rows, 5));
    rows.truncate(5);
    assert_eq!(places(&rows, &from, &to), Err(Gone));
    rows.push(said("Run cargo te"));
    assert_eq!(places(&rows, &from, &to), Err(Gone));

    // The rows were replaced by another list (what a Thread that loads does when the agent tells its own history).
    let mut rows = thread();
    let (from, to) = (end(&rows, 0), end(&rows, 3));
    rows = thread();
    assert_eq!(places(&rows, &from, &to), Err(Gone));
}

#[test]
fn an_end_that_stopped_being_a_message_is_gone_too() {
    let mut rows = thread();
    let (from, to) = (end(&rows, 0), end(&rows, 3));
    rows[3] = tool("replaced");
    assert_eq!(places(&rows, &from, &to), Err(Gone));
    assert_eq!(End::place(&to, &rows), None);
    assert_eq!(from.place(&rows), Some(0));
}

#[test]
fn the_answer_that_is_being_written_is_one_range_end_from_its_first_word_to_its_last() {
    let mut rows = thread();
    let (from, to) = (end(&rows, 3), end(&rows, 5));
    let early = made("Codex", &rows, &from, &to, Some(5)).expect("a range");
    assert!(early.writing, "the agent is writing the last message of it");
    assert!(early.markdown.ends_with("Run cargo te\n"));
    // It grows in place, and a row of what the agent did goes in before the waiting message of the person: the range is the same range, with more words in it.
    if let Some(Item::Said(text)) = rows.get_mut(5) {
        text.push_str("st, then it passes.");
    }
    rows.insert(6, tool("cargo test"));
    let later = made("Codex", &rows, &from, &to, Some(5)).expect("the same range");
    assert_eq!(later.places, early.places);
    assert!(later.markdown.ends_with("Run cargo test, then it passes.\n"), "{}", later.markdown);
    assert_eq!(later.messages, early.messages);
    // The writing is over, or it is another row that is written: the range is whole.
    assert!(!made("Codex", &rows, &from, &to, None).expect("a range").writing);
    assert!(!made("Codex", &rows, &from, &to, Some(7)).expect("a range").writing, "a row after the range is no part of it");
    assert!(!made("Codex", &rows, &from, &to, Some(2)).expect("a range").writing, "nor is a row before it");
    assert!(made("Codex", &rows, &from, &end(&rows, 7), Some(5)).expect("a longer range").writing, "a range that goes past the written row holds it");
}

#[test]
fn rows_that_come_in_outside_the_range_change_nothing_of_it_and_rows_inside_it_are_in_it() {
    let mut rows = thread();
    let (from, to) = (end(&rows, 3), end(&rows, 4));
    let before = made("Codex", &rows, &from, &to, None).expect("a range");
    rows.insert(0, said("A new answer at the head"));
    rows.push(user("A later message"));
    // The messages stand at 4 and 5 now: one more goes in right after the last of them.
    rows.insert(6, said("An answer after it"));
    let after = made("Codex", &rows, &from, &to, None).expect("the same range");
    assert_eq!(after.markdown, before.markdown, "what is outside is not in it");
    assert_eq!(after.places, Places { first: 4, last: 5 });
    assert!(!after.markdown.contains("A new answer") && !after.markdown.contains("A later message") && !after.markdown.contains("An answer after it"));
    // A row that goes in between the ends is in the range.
    rows.insert(5, tool("cargo fmt"));
    let inside = made("Codex", &rows, &from, &to, None).expect("a range");
    assert!(inside.markdown.contains("`cargo fmt`"), "{}", inside.markdown);
    assert_ne!(inside.markdown, before.markdown);
}

#[test]
fn what_is_drawn_of_a_document_is_all_of_it_up_to_the_limit_and_whole_lines_after_it() {
    assert_eq!(shown(""), ("", 0));
    assert_eq!(shown("a\nb\n"), ("a\nb\n", 0));
    let exact = "x".repeat(MOST_SHOWN);
    assert_eq!(shown(&exact), (exact.as_str(), 0), "a document of the limit is drawn whole");

    // Lines of 99 letters and a line break: the part that is drawn ends at a line break, the rest is counted by its lines, and the two put together are the document.
    let lines: Vec<String> = (0..2_000).map(|at| format!("{at:04}{}", "y".repeat(95))).collect();
    let document = lines.join("\n") + "\n";
    let (drawn, left) = shown(&document);
    assert!(drawn.len() <= MOST_SHOWN && drawn.ends_with('\n'));
    assert!(left > 0 && left < 2_000);
    assert_eq!(drawn.lines().count() + left, 2_000);
    assert_eq!(&document[drawn.len()..].lines().count(), &left);
    assert!(document.starts_with(drawn), "what is drawn is the beginning of what is copied, letter for letter");
}

#[test]
fn a_document_is_cut_where_a_letter_ends_and_a_single_line_longer_than_the_limit_is_drawn_to_it() {
    // One letter of one byte first, so that the limit falls inside a letter of four.
    let heavy = format!("a{}", "\u{1f600}".repeat(MOST_SHOWN / 4 + 10));
    let (drawn, left) = shown(&heavy);
    assert!(drawn.len() < MOST_SHOWN && drawn.len() > MOST_SHOWN - 4 && heavy.starts_with(drawn), "never in the middle of a letter: {}", drawn.len());
    assert_eq!(left, 1, "what is left of the one line is one line");
    let spread = format!("{}\n{}", "é".repeat(MOST_SHOWN), "é".repeat(MOST_SHOWN));
    let (drawn, left) = shown(&spread);
    assert!(spread.starts_with(drawn) && drawn.ends_with("é") && drawn.len() <= MOST_SHOWN);
    assert!(left >= 1);
}

#[test]
fn a_range_of_a_long_thread_is_made_whole_and_what_is_drawn_of_it_is_cut_for_the_card_alone() {
    let mut items = Vec::new();
    for at in 0..2_000 {
        items.push(user(&format!("Question {at}: {}", "why ".repeat(20))));
        items.push(said(&format!("Answer {at}: {}\n\n```sh\necho {at}\n```", "because ".repeat(30))));
    }
    let rows = Rows::new(items);
    let (from, to) = (end(&rows, 0), end(&rows, 3_999));
    let range = made("Codex", &rows, &from, &to, None).expect("the whole Thread as a range");
    assert_eq!(range.messages, 4_000);
    assert_eq!(range.places, Places { first: 0, last: 3_999 });
    assert!(range.markdown.len() > MOST_SHOWN * 5, "{}", range.markdown.len());
    assert!(range.markdown.contains("Question 1999") && range.markdown.contains("Answer 1999"), "the copy holds the end of it");
    let (drawn, left) = shown(&range.markdown);
    assert!(left > 0 && drawn.len() <= MOST_SHOWN);
    assert!(range.markdown.starts_with(drawn));
    assert_eq!(range.lines, range.markdown.lines().count());
}
