//! A run of a Thread's messages as a document (`range_markdown`): the rows from one message to another with both in, written by the very rule that writes the whole Thread, and nothing of any
//! row outside them. Pure: no window, no agent, and no file is opened.

use super::*;
use crate::chat::{Detail, Tool};
use crate::testkit::scratch::Scratch;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn tool(title: &str, state: ToolState) -> Item {
    Item::Tool(Tool {
        id: title.into(),
        title: title.into(),
        kind: "execute".into(),
        state,
        details: vec![Detail::Output(format!("OUTPUT-OF-{title}"))],
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn footer(how: How, words: &str) -> Item {
    Item::Footer { how, words: words.into(), secs: 3 }
}

/// A Thread with something of every kind between its messages, every word of it unique: what is in a range can be told from what is not by a search.
fn thread() -> Vec<Item> {
    vec![
        user("FIRST-QUESTION"),                                     // 0
        Item::Thought("THOUGHT-ZERO".into()),                       // 1
        said("ANSWER-ONE"),                                         // 2
        tool("TOOL-ONE", ToolState::Done),                          // 3
        tool("TOOL-TWO", ToolState::Failed),                        // 4
        said("ANSWER-TWO"),                                         // 5
        footer(How::Failed, "FAILED-ONE"),                          // 6
        user("SECOND-QUESTION"),                                    // 7
        Item::Note { text: "QUIET-NOTE".into(), bad: false },       // 8
        said("ANSWER-THREE"),                                       // 9
        Item::Note { text: "BAD-NOTE".into(), bad: true },          // 10
        tool("TOOL-THREE", ToolState::Done),                        // 11
        footer(How::Fine, "FINE-ONE"),                              // 12
        user("THIRD-QUESTION"),                                     // 13
        said("ANSWER-FOUR"),                                        // 14
        footer(How::Stopped, "STOPPED-ONE"),                        // 15
    ]
}

#[test]
fn a_range_is_the_document_of_its_rows_alone_with_both_ends_in_it() {
    let items = thread();
    let range = range_markdown("Claude Code", &items, 2, 9);
    let expected = "# Thread with Claude Code (excerpt)\n\n## Claude Code\n\nANSWER-ONE\n\n- `TOOL-ONE`\n- `TOOL-TWO` (failed)\n\nANSWER-TWO\n\n> FAILED-ONE\n\n## You\n\nSECOND-QUESTION\n\n## Claude Code\n\nANSWER-THREE\n";
    assert_eq!(range, expected);
}

#[test]
fn nothing_of_any_row_outside_the_range_is_in_it() {
    let items = thread();
    for (first, last, outside) in [
        (2, 9, vec!["FIRST-QUESTION", "THOUGHT-ZERO", "BAD-NOTE", "TOOL-THREE", "FINE-ONE", "THIRD-QUESTION", "ANSWER-FOUR", "STOPPED-ONE"]),
        (7, 7, vec!["FIRST-QUESTION", "ANSWER-ONE", "TOOL-ONE", "FAILED-ONE", "ANSWER-THREE", "BAD-NOTE", "THIRD-QUESTION", "STOPPED-ONE"]),
        (13, 14, vec!["FIRST-QUESTION", "SECOND-QUESTION", "ANSWER-THREE", "BAD-NOTE", "TOOL-THREE", "FAILED-ONE"]),
    ] {
        let range = range_markdown("Codex", &items, first, last);
        assert!(!range.is_empty(), "{first}..{last}");
        for word in outside {
            assert!(!range.contains(word), "{first}..{last}: {word} is outside the range and must not be in it:\n{range}");
        }
    }
    // The tools that stand before the first message and after the last are not in a range that is between two messages.
    let range = range_markdown("Codex", &items, 5, 7);
    assert!(range.contains("ANSWER-TWO") && range.contains("FAILED-ONE") && range.contains("SECOND-QUESTION"), "{range}");
    assert!(!range.contains("TOOL-ONE") && !range.contains("TOOL-TWO") && !range.contains("QUIET-NOTE") && !range.contains("ANSWER-THREE"), "{range}");
}

#[test]
fn the_two_ends_may_be_given_in_either_order_and_one_message_is_a_range_of_one() {
    let items = thread();
    assert_eq!(range_markdown("Codex", &items, 9, 2), range_markdown("Codex", &items, 2, 9));
    assert_eq!(range_markdown("Codex", &items, 14, 7), range_markdown("Codex", &items, 7, 14));
    let one = range_markdown("Codex", &items, 7, 7);
    assert_eq!(one, "# Thread with Codex (excerpt)\n\n## You\n\nSECOND-QUESTION\n");
}

#[test]
fn an_end_that_is_no_message_or_no_row_makes_no_document() {
    let items = thread();
    // A tool, a thought, a footer, a note: what the agent did is in a range between messages, never an end of it.
    for not in [1, 3, 4, 6, 8, 10, 11, 12, 15] {
        assert_eq!(range_markdown("Codex", &items, 2, not), "", "the row {not} is no message");
        assert_eq!(range_markdown("Codex", &items, not, 9), "", "the row {not} is no message");
    }
    assert_eq!(range_markdown("Codex", &items, 2, items.len()), "", "a place that is not there");
    assert_eq!(range_markdown("Codex", &items, 99, 100), "");
    assert_eq!(range_markdown("Codex", &[], 0, 0), "");
    assert_eq!(range_markdown("Codex", &[said("  \n")], 0, 0), "", "an answer of blanks is no message");
    assert!(is_message(&user("")) && is_message(&said("a")) && !is_message(&said(" ")) && !is_message(&Item::Thought("a".into())));
}

#[test]
fn a_range_leaves_out_what_the_whole_thread_leaves_out_and_says_what_it_says() {
    // A range from the first row to the last that are messages is the whole Thread's document under another title: the same rule writes both.
    let items = vec![
        user("one"),
        Item::Thought("THOUGHT".into()),
        tool("cargo test", ToolState::Failed),
        Item::Note { text: "QUIET".into(), bad: false },
        Item::Checkpoint { turn: 1, scope: "s".into(), root: "/w".into(), files: 2 },
        footer(How::Fine, "FINE"),
        footer(How::Failed, "It broke\n\nTwice"),
        Item::Plan(vec![crate::chat::Step { what: "Fix it".into(), status: StepStatus::Doing }]),
        said("two"),
    ];
    let whole = thread_markdown("Cursor Agent", &items);
    let range = range_markdown("Cursor Agent", &items, 0, 8);
    assert_eq!(range.replacen("# Thread with Cursor Agent (excerpt)", "# Thread with Cursor Agent", 1), whole);
    for left_out in ["THOUGHT", "QUIET", "FINE", "OUTPUT-OF"] {
        assert!(!range.contains(left_out), "{left_out}: {range}");
    }
    assert!(range.contains("> It broke\n>\n> Twice") && range.contains("- [ ] Fix it (in progress)") && range.contains("- `cargo test` (failed)"), "{range}");
}

#[test]
fn the_files_of_a_message_are_named_and_never_opened() {
    let scratch = Scratch::new("range-files");
    let secret = scratch.path().join("notes.txt");
    std::fs::write(&secret, "WORDS-INSIDE-THE-FILE").expect("a file to name");
    let items = vec![
        Item::User { text: "look at these".into(), queued: false, files: vec![secret.display().to_string(), "/no/such/place/shot.png".into()] },
        said("seen"),
    ];
    let range = range_markdown("Codex", &items, 0, 1);
    assert!(range.contains("Attached: ") && range.contains("notes.txt") && range.contains("/no/such/place/shot.png"), "{range}");
    assert!(!range.contains("WORDS-INSIDE-THE-FILE"), "what a file holds is not in it: {range}");
}

#[test]
fn unicode_goes_through_whole_and_a_name_that_is_cut_is_cut_between_graphemes() {
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    let words = format!("Привет, мир \u{3053}\u{3093}\u{306b}\u{3061}\u{306f} e\u{301} {family} \u{5e9}\u{5dc}\u{5d5}\u{5dd} \u{1f600}");
    let items = vec![user(&words), said(&format!("**{words}**")), tool(&family.repeat(300), ToolState::Done), user("end")];
    let range = range_markdown("Агент", &items, 0, 3);
    assert!(range.starts_with("# Thread with Агент (excerpt)\n"), "{range}");
    assert!(range.contains(&format!("## You\n\n{words}\n\n## Агент\n\n**{words}**\n")), "{range}");
    // A command that is longer than a title is cut at a grapheme: the family of four is never left in pieces.
    let list = range.lines().find(|line| line.starts_with("- `")).expect("the tool is a line of a list");
    let inside = list.trim_start_matches("- `").trim_end_matches('`');
    assert_eq!(inside.chars().filter(|ch| *ch == '\u{200d}').count() % 3, 0, "whole families only: {inside}");
    assert!(inside.chars().count() > 100 && inside.chars().count() <= MOST_TITLE * 7, "{}", inside.chars().count());
}

#[test]
fn fences_that_an_answer_left_open_are_shut_inside_the_range_and_nested_ones_stay_as_written() {
    // An answer that was cut short in a block of code would hold every heading under it: shut inside the range, the next message is not in the block.
    let items = vec![said("Here it is:\n\n```rust\nfn main() {"), user("and then?"), said("ok")];
    let range = range_markdown("Codex", &items, 0, 2);
    assert!(range.contains("```rust\nfn main() {\n```\n\n## You\n\nand then?"), "{range}");
    // A fence of four ticks that holds a fence of three is one block: nothing is added to it, and nothing is taken away.
    let nested = "Write it like this:\n\n````md\n```rust\nfn main() {}\n```\n````\n\nThat is all.";
    let range = range_markdown("Codex", &[said(nested), user("thanks")], 0, 1);
    assert!(range.contains(&format!("## Codex\n\n{nested}\n\n## You\n\nthanks\n")), "{range}");
    // Tildes that hold ticks, and the other way round.
    let mixed = "~~~\n```\nnot a fence inside\n~~~\n\nafter";
    let range = range_markdown("Codex", &[said(mixed)], 0, 0);
    assert!(range.contains(&format!("\n{mixed}\n")), "{range}");
    // A quote that holds a fence is a quote, line by line, and what follows it is not in it.
    let items = vec![user("go"), Item::Note { text: "```\nbroke".into(), bad: true }, said("later")];
    let range = range_markdown("Codex", &items, 0, 2);
    assert!(range.contains("> ```\n> broke\n\n## Codex\n\nlater\n"), "{range}");
}

#[test]
fn a_long_range_is_every_message_of_it_in_order_and_none_of_the_others() {
    let mut items = Vec::new();
    for at in 0..3_000 {
        items.push(user(&format!("QUESTION-{at:05}")));
        items.push(tool(&format!("TOOL-{at:05}"), ToolState::Done));
        items.push(said(&format!("ANSWER-{at:05}\n\n```sh\necho {at}\n```")));
    }
    // From the question 100 to the answer 2,499.
    let (first, last) = (100 * 3, 2_499 * 3 + 2);
    let range = range_markdown("Codex", &items, last, first);
    let mut at = 0;
    for number in 100..2_500 {
        for word in [format!("QUESTION-{number:05}"), format!("TOOL-{number:05}"), format!("ANSWER-{number:05}")] {
            let found = range[at..].find(&word).unwrap_or_else(|| panic!("{word} is in the range, after the one before it"));
            at += found + word.len();
        }
    }
    assert!(!range.contains("QUESTION-00099") && !range.contains("ANSWER-00099") && !range.contains("TOOL-00099"));
    assert!(!range.contains("QUESTION-02500") && !range.contains("ANSWER-02500") && !range.contains("TOOL-02500"));
    assert_eq!(range.matches("## You").count(), 2_400);
    assert_eq!(range.matches("```sh").count(), 2_400);
    assert_eq!(range.matches("\n```\n").count(), 2_400);
}
