//! How many comments the words of a review have (`Reading::total`): how many more there were than the words tell is a number that is read from the words,
//! and words that come from anywhere (a draft that was pasted, a file that was kept) may give any number there is.

use crate::diff::{self, Comment, Hunk, Line, Side};

/// A review of one comment, in the words that go to the agent.
fn words() -> String {
    let lines = vec![
        Line { side: Side::Context, text: "a".to_string(), old: Some(1), new: Some(1) },
        Line { side: Side::Added, text: "b".to_string(), old: None, new: Some(2) },
    ];
    let hunk = Hunk { head: "@@ -1,1 +1,2 @@".to_string(), lines };
    diff::review_for_agent(&[Comment::on("a.rs", &hunk.lines[1], "Why?").in_hunk(&hunk, 1)])
}

#[test]
fn words_that_say_as_many_more_comments_as_a_number_can_count_do_not_add_up_past_it() {
    let text = format!("{}\n... and {} more comments\n", words().trim_end(), usize::MAX);
    let reading = diff::read_review(&text).expect("the words of a review");
    assert_eq!((reading.told.len(), reading.more), (1, usize::MAX), "{text}");
    assert_eq!(reading.total(), usize::MAX, "one comment and all that can be counted are no fewer than all that can be counted");
}

#[test]
fn words_that_say_a_few_more_comments_are_counted_as_they_say() {
    let text = format!("{}\n... and 7 more comments\n", words().trim_end());
    let reading = diff::read_review(&text).expect("the words of a review");
    assert_eq!((reading.told.len(), reading.more, reading.total()), (1, 7, 8), "{text}");
}
