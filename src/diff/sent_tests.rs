//! What a comment on a line of a change says of itself once it was handed to an agent (`Sent`): it stays on its line, says to whom and when, and words
//! written over it make it ready to be handed over again. The window keeps the review after a hand-over (`workspace::peek`), and these are the rules of
//! the comment it keeps.

use crate::diff::{self, Comment, Line, Sent, Side};
use std::time::{Duration, UNIX_EPOCH};

fn line() -> Line {
    Line { side: Side::Added, text: "Run it with cargo run.".to_string(), old: None, new: Some(5) }
}

fn at(secs: u64) -> std::time::SystemTime {
    UNIX_EPOCH + Duration::from_secs(secs)
}

#[test]
fn a_comment_that_was_just_written_is_ready_to_be_handed_over_and_was_not() {
    let comment = Comment::on("README.md", &line(), "Add the build command too.");
    assert_eq!(comment.sent, Sent::Not);
    assert!(comment.is_ready(), "nobody was told of it yet");
}

#[test]
fn a_comment_that_was_handed_over_says_to_whom_and_when_and_is_not_ready_again() {
    let mut comment = Comment::on("README.md", &line(), "Add the build command too.");
    comment.hand_over("Alpha", at(1_000));
    assert_eq!(comment.sent, Sent::To { who: "Alpha".to_string(), at: at(1_000) });
    assert!(!comment.is_ready(), "it went; it is not handed over a second time");
}

#[test]
fn words_written_over_a_handed_over_comment_make_it_ready_again_and_the_same_words_do_not() {
    let mut comment = Comment::on("README.md", &line(), "Add the build command too.");
    comment.hand_over("Alpha", at(1_000));
    comment.rewrite("Add the build command too.".to_string());
    assert!(matches!(comment.sent, Sent::To { .. }), "the same words are no edit");
    comment.rewrite("Add the build command, and the test one.".to_string());
    assert_eq!(comment.sent, Sent::Edited);
    assert!(comment.is_ready(), "an edited comment goes with the next hand-over");
    assert_eq!(comment.said, "Add the build command, and the test one.");
}

#[test]
fn words_written_over_a_comment_that_was_never_handed_over_leave_it_new() {
    let mut comment = Comment::on("README.md", &line(), "Add the build command too.");
    comment.rewrite("Add it.".to_string());
    assert_eq!(comment.sent, Sent::Not, "there was nothing handed over to be written over");
}

#[test]
fn an_edited_comment_that_is_handed_over_again_is_sent_again_to_the_one_that_has_it_now() {
    let mut comment = Comment::on("README.md", &line(), "One.");
    comment.hand_over("Alpha", at(1_000));
    comment.rewrite("Two.".to_string());
    comment.hand_over("Beta", at(2_000));
    assert_eq!(comment.sent, Sent::To { who: "Beta".to_string(), at: at(2_000) });
}

#[test]
fn a_comment_keeps_what_it_says_of_itself_when_the_change_moves_under_it() {
    let diff = diff::parse("@@ -1,3 +1,5 @@\n # alpha\n \n A small parser.\n+\n+Run it with cargo run.\n");
    let hunk = &diff.hunks[0];
    let at_line = hunk.lines.len() - 1;
    let mut comments = vec![Comment::on("README.md", &hunk.lines[at_line], "Add the build command too.").in_hunk(hunk, at_line)];
    comments[0].hand_over("Alpha", at(1_000));
    diff::follow(&mut comments, "README.md", &diff);
    assert!(matches!(comments[0].sent, Sent::To { .. }), "following the line does not forget that it went");
}

#[test]
fn the_tally_counts_new_edited_and_sent_comments_and_their_files() {
    let mut first = Comment::on("README.md", &line(), "a");
    first.hand_over("Alpha", at(1));
    let mut second = Comment::on("src/a.rs", &line(), "b");
    second.hand_over("Alpha", at(1));
    second.rewrite("b again".to_string());
    let third = Comment::on("src/a.rs", &line(), "c");
    let tally = diff::tally(&[first, second, third]);
    assert_eq!((tally.total, tally.files), (3, 2));
    assert_eq!((tally.new, tally.edited, tally.sent), (1, 1, 1));
    assert_eq!(tally.ready(), 2, "the new and the edited go with the next hand-over");
    assert_eq!(diff::tally(&[]), diff::Tally::default());
}

#[test]
fn the_number_of_a_line_is_the_new_files_unless_the_line_was_taken_out() {
    let added = Comment::on("a", &line(), "x");
    assert_eq!(added.number(), Some((5, false)));
    let removed = Comment::on("a", &Line { side: Side::Removed, text: "gone".to_string(), old: Some(3), new: None }, "x");
    assert_eq!(removed.number(), Some((3, true)), "a removed line has the old file's number");
    let context = Comment::on("a", &Line { side: Side::Context, text: "same".to_string(), old: Some(2), new: Some(4) }, "x");
    assert_eq!(context.number(), Some((4, false)), "a line that stays is told by the new file");
    let none = Comment::on("a", &Line { side: Side::Note, text: String::new(), old: None, new: None }, "x");
    assert_eq!(none.number(), None);
}
