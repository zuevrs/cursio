//! "Discard" of the review's comments asks once more, in the place where the question of a file's Discard is kept: what tells the questions apart must hold.

use super::*;

#[test]
fn the_question_of_the_comments_is_no_file_and_no_piece_of_one() {
    let key = review_key();
    assert_ne!(key, hunk_key("comments", ""), "a piece of a file that is called `comments` is a question of its own");
    assert_ne!(key, (Group::Changes, "comments".to_string()), "so is the Discard of a file that is called `comments`");
    assert!(key.1.starts_with('\u{0}'), "no name of a file begins with the NUL that this one does");
}

#[test]
fn the_second_press_takes_the_comments_back_and_a_question_of_a_file_in_between_does_not() {
    let t = Instant::now();
    let after = |millis: u64| t + Duration::from_millis(millis);
    let mut ask: confirm::Confirm<(Group, String)> = confirm::Confirm::default();
    assert!(!ask.press(review_key(), after(0), false), "the first press asks");
    assert!(!ask.press(review_key(), after(40), false), "the second click of a double click is not the answer");
    assert!(!ask.press((Group::Changes, "a.rs".to_string()), after(1_000), false), "the Discard of a file is a question of its own");
    assert!(!ask.press(review_key(), after(2_000), false), "and it let the first question go");
    assert!(ask.press(review_key(), after(2_800), false), "the same question, once it could be read, is the answer");
    assert_eq!(ask.asked(), None, "it is answered once");
}
