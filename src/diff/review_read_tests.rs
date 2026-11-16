//! The words of a review read back (`read_review`, b2077, N22): the chip that stands for a review in the field and in the sent message says how many
//! comments there are and in how many files, and lists each with its file, its line, the side of the change and the person's words, and all of it is read
//! from the very words that go to the agent (`review_for_agent`), so that the chip and the message cannot differ.

use crate::diff::{self, Comment, Hunk, Line, Reading, Side, Told};

fn line(side: Side, text: &str, old: Option<usize>, new: Option<usize>) -> Line {
    Line { side, text: text.to_string(), old, new }
}

/// A piece of a change: a line taken out, two put in and one that stayed.
fn hunk() -> Hunk {
    Hunk {
        head: "@@ -10,3 +10,4 @@ fn main()".to_string(),
        lines: vec![
            line(Side::Context, "let a = 1;", Some(10), Some(10)),
            line(Side::Removed, "let b = 2;", Some(11), None),
            line(Side::Added, "let b = 3;", None, Some(11)),
            line(Side::Added, "let c = 4;", None, Some(12)),
        ],
    }
}

/// A comment on the `at`th line of `hunk()`, as the window makes it.
fn note(path: &str, at: usize, said: &str) -> Comment {
    let hunk = hunk();
    Comment::on(path, &hunk.lines[at], said).in_hunk(&hunk, at)
}

#[test]
fn the_words_that_went_to_the_agent_are_read_back_comment_by_comment() {
    let comments = [note("src/diff.rs", 2, "Use the constant here."), note("src/diff.rs", 1, "Why was this taken out?"), note("src/main.rs", 0, "Say why.")];
    let text = diff::review_for_agent(&comments);
    let reading = diff::read_review(&text).expect("the words of a review");
    assert_eq!((reading.total(), reading.files(), reading.more), (3, 2, 0));
    assert_eq!(
        reading.told,
        [
            Told { path: "src/diff.rs".into(), number: Some(11), old: false, said: "Use the constant here.".into(), gone: false },
            Told { path: "src/diff.rs".into(), number: Some(11), old: true, said: "Why was this taken out?".into(), gone: false },
            Told { path: "src/main.rs".into(), number: Some(10), old: false, said: "Say why.".into(), gone: false },
        ],
        "the file, the number, the side of the change and the words of each, in the order that they were told: {text}"
    );
}

#[test]
fn a_line_that_is_gone_a_fence_in_the_block_and_more_than_the_most_are_read_as_they_were_written() {
    let mut gone = note("a.md", 3, "Still wanted?");
    gone.gone = true;
    // A line of a markdown file may be a fence, and the block is then fenced by more backticks.
    let mut fenced = note("b.md", 2, "What is this fence?");
    fenced.line = "```rust".to_string();
    fenced.after = vec![line(Side::Context, "```", Some(12), Some(12))];
    let mut comments = vec![gone, fenced];
    comments.extend((0..diff::MOST_COMMENTS + 3).map(|n| note("c.rs", 1, &format!("words {n}"))));
    let text = diff::review_for_agent(&comments);
    assert!(text.contains("````"), "the block has a longer fence than the one inside it: {text}");
    let reading = diff::read_review(&text).expect("the words of a review");
    assert_eq!(reading.told.len(), diff::MOST_COMMENTS, "what is in the words");
    assert_eq!(reading.more, 5, "what was left out of them is told as a number: {text}");
    assert_eq!(reading.total(), diff::MOST_COMMENTS + 5);
    assert!(reading.told[0].gone && !reading.told[1].gone, "{:?}", &reading.told[..2]);
    assert_eq!(reading.told[1].said, "What is this fence?", "the words after the fence are the words, not the end of it");
    assert_eq!(reading.files(), 3);
}

#[test]
fn what_a_person_wrote_cannot_pass_for_the_line_of_another_comment() {
    let hostile = "`evil.rs`, line 1 (added):";
    let text = diff::review_for_agent(&[note("a.rs", 2, hostile), note("b.rs", 0, "fine")]);
    let reading = diff::read_review(&text).expect("the words of a review");
    assert_eq!(reading.told.len(), 2, "{text}");
    assert_eq!(reading.told[0].said, hostile, "the words are read as words");
    assert_eq!(reading.told[1].path, "b.rs");
    assert_eq!(diff::read_review("Review comments on the uncommitted changes (git diff):\n\n`a.rs`, line 1 (added):\nno fence here\n"), None, "a block that is cut short is no comment");
}

#[test]
fn words_that_are_not_a_review_are_not_read_as_one() {
    assert_eq!(diff::read_review(""), None);
    assert_eq!(diff::read_review("hello"), None);
    assert_eq!(diff::read_review(&format!("{}\n", diff::REVIEW_HEAD)), None, "a head and no comment is no review");
    assert_eq!(diff::read_review(&diff::review_for_agent(&[])), None);
    let text = diff::review_for_agent(&[note("a.rs", 2, "x")]);
    assert_eq!(diff::read_review(&format!("Not the head\n{}", text.split_once('\n').map_or("", |(_, rest)| rest))), None);
    assert_eq!(Reading::default().total(), 0);
}

#[test]
fn the_file_under_a_chip_is_known_by_its_name_and_read_bounded() {
    let dir = std::env::temp_dir().join(format!("cursio-review-read-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let name = |file: &str| dir.join(file).to_string_lossy().into_owned();
    assert!(diff::is_review_file(&name("review-3fa2b1c4d5e6.md"), &dir));
    assert!(!diff::is_review_file(&name("review-3fa2b1c4d5e6.txt"), &dir), "a review is a markdown file");
    assert!(!diff::is_review_file(&name("paste-3fa2b1c4d5e6.md"), &dir), "and is called by its word");
    assert!(!diff::is_review_file("/elsewhere/review-3fa2b1c4d5e6.md", &dir), "and is in the folder of the window's own files");

    let words = diff::review_for_agent(&[note("a.rs", 2, "x"), note("b.rs", 1, "y")]);
    std::fs::write(name("review-0000000000a1.md"), &words).expect("a file");
    assert_eq!(diff::review_text_of_file(&name("review-0000000000a1.md")).as_deref(), Some(words.as_str()));
    assert_eq!(diff::read_review_file(&name("review-0000000000a1.md")).map(|reading| (reading.total(), reading.files())), Some((2, 2)));

    std::fs::write(name("review-0000000000a2.md"), "hello").expect("a file");
    assert_eq!(diff::read_review_file(&name("review-0000000000a2.md")), None, "a file with the name of a review that is not one is not told as one");
    assert_eq!(diff::read_review_file(&name("review-0000000000a3.md")), None, "a file that is gone says nothing");
    std::fs::write(name("review-0000000000a4.md"), format!("{words}{}", "x".repeat(600 * 1024))).expect("a file");
    assert_eq!(diff::review_text_of_file(&name("review-0000000000a4.md")), None, "and one that has grown is not read whole");
    let _ = std::fs::remove_dir_all(&dir);
}
