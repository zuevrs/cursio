//! The plain rules of the chip of a review: what stands under its name, what it says when it is rested on (each comment with its file, its line, the side
//! of the change and the words), what a file of a review says for a card, and that the kind is the last and is a markdown file called by its word. What the
//! field does with the chip is `workspace::peek::review_chip_tests`, and what the agent is told is `acp::tests::review_notes`.

use super::*;
use crate::diff::{Comment, Hunk, Line, Side};

/// A piece of a change: a line taken out, two put in and one that stayed.
fn hunk() -> Hunk {
    Hunk {
        head: "@@ -10,3 +10,4 @@ fn main()".to_string(),
        lines: vec![
            Line { side: Side::Context, text: "let a = 1;".to_string(), old: Some(10), new: Some(10) },
            Line { side: Side::Removed, text: "let b = 2;".to_string(), old: Some(11), new: None },
            Line { side: Side::Added, text: "let b = 3;".to_string(), old: None, new: Some(11) },
            Line { side: Side::Added, text: "let c = 4;".to_string(), old: None, new: Some(12) },
        ],
    }
}

/// The words of a review of comments on the `at`th line of `hunk()`: the file, the line and what was written, each.
fn words_of(comments: &[(&str, usize, &str)]) -> String {
    let hunk = hunk();
    let comments: Vec<Comment> = comments.iter().map(|(path, at, said)| Comment::on(path, &hunk.lines[*at], said).in_hunk(&hunk, *at)).collect();
    crate::diff::review_for_agent(&comments)
}

#[test]
fn a_chip_says_how_many_comments_in_how_many_files_under_its_name() {
    let reading = |comments: &[(&str, usize, &str)]| crate::diff::read_review(&words_of(comments)).expect("a review");
    assert_eq!(under(&reading(&[("src/diff.rs", 2, "Use the constant here.")])), "1 comment \u{b7} 1 file");
    assert_eq!(
        under(&reading(&[("src/diff.rs", 2, "Use the constant here."), ("src/diff.rs", 1, "Say why."), ("src/main.rs", 0, "Is this still needed?")])),
        "3 comments \u{b7} 2 files"
    );
}

#[test]
fn the_chip_lists_each_comment_with_its_file_its_line_the_side_of_the_change_and_the_words_when_it_is_rested_on() {
    let words = words_of(&[("src/diff.rs", 2, "Use the constant here."), ("src/diff.rs", 1, "Say why this is capped."), ("src/workspace/peek.rs", 0, "Is this still needed?")]);
    let said = tip_of(&words).expect("a tip");
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines[0], "3 review comments on the uncommitted changes");
    assert_eq!(lines[1], "src/diff.rs:11 \u{b7} R \u{b7} Use the constant here.");
    assert_eq!(lines[2], "src/diff.rs:11 \u{b7} L \u{b7} Say why this is capped.", "a line that was taken out is a number of the old file, the left side");
    assert_eq!(lines[3], "src/workspace/peek.rs:10 \u{b7} R \u{b7} Is this still needed?");
    assert_eq!(lines.len(), 4);
    assert_eq!(Kind::Review.tip(&words), Some(said), "the kind says the same");
    // What is not a review says nothing, and so does nothing.
    assert_eq!(tip_of(""), None);
    assert_eq!(tip_of("hello"), None);
    assert_eq!(Kind::Diff.tip(&words), None);
}

#[test]
fn a_long_list_names_the_first_twelve_cuts_long_words_and_says_how_many_more() {
    let long = "w".repeat(200);
    let mut comments: Vec<(&str, usize, &str)> = vec![("a.rs", 2, long.as_str())];
    comments.extend((0..crate::diff::MOST_COMMENTS + 5).map(|_| ("b.rs", 1, "short")));
    let said = tip_of(&words_of(&comments)).expect("a tip");
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines[0], format!("{} review comments on the uncommitted changes", crate::diff::MOST_COMMENTS + 6), "those left out of the words are counted too");
    assert_eq!(lines.len(), 1 + MOST_LISTED + 1, "the head, the twelve, and the line that says how many more: {said}");
    assert_eq!(lines[MOST_LISTED + 1], format!("\u{2026} and {} more", crate::diff::MOST_COMMENTS + 6 - MOST_LISTED));
    assert!(lines[1].ends_with('\u{2026}') && lines[1].chars().count() < 130, "{}", lines[1]);
}

#[test]
fn a_card_finds_what_it_says_in_the_file_and_a_file_that_is_no_review_says_nothing() {
    let dir = crate::chat::context_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("review-0a1b2c3d{:04x}.md", std::process::id() & 0xffff));
    std::fs::write(&path, words_of(&[("src/diff.rs", 2, "Use the constant here."), ("src/main.rs", 0, "Say why.")])).unwrap();
    let path = path.to_string_lossy().into_owned();
    let (tip, under) = sent_words(&path).expect("words");
    assert_eq!(under, "2 comments \u{b7} 2 files");
    assert!(tip.contains("src/diff.rs:11") && tip.contains("Say why."), "{tip}");
    let gone = dir.join("review-ffffffffffff.md").to_string_lossy().into_owned();
    assert_eq!(sent_words(&gone), None);
    // A file that is no review's, with the name of one, is not read as one.
    let other = dir.join(format!("review-111111{:06x}.md", std::process::id() & 0xffffff));
    std::fs::write(&other, "hello").unwrap();
    let other = other.to_string_lossy().into_owned();
    assert_eq!(sent_words(&other), None, "words that are no review's are not one");
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&other);
}

#[test]
fn the_kind_is_the_eleventh_and_is_a_markdown_file_called_by_its_word() {
    // Mended to the NEW fact (b2604): the window that a key took the picture of is a kind that came after the review, so the kinds are twelve and the review is the one before the last.
    // MENDED to the NEW fact: more kinds came after the window, so the review is the eleventh and the window the twelfth, counted from the start.
    assert_eq!(Kind::ALL.get(10), Some(&Kind::Review), "a new kind goes at the end of the list: the window is after the review");
    assert_eq!(Kind::ALL.get(11), Some(&Kind::Window));
    assert_eq!(Kind::Review.word(), "review");
    assert_eq!(Kind::Review.title(), "Review");
    assert_eq!(Kind::Review.extension(), "md");
    assert_eq!(Kind::Review.icon(), crate::assets::CHAT);
    assert_eq!(Kind::Review.lead(), "The review");
    let dir = std::path::Path::new("/tmp/cursio-context");
    assert_eq!(context::kind_of_file("/tmp/cursio-context/review-3fa2b1c4d5e6.md", dir), Some(Kind::Review));
    assert_eq!(context::kind_of_file("/tmp/other/review-3fa2b1c4d5e6.md", dir), None);
}
