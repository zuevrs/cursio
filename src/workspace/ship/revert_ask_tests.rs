//! "Discard hunk" asks once more before it throws one piece of a change away, and keeps its question with the one that Discard asks: what tells the two apart must hold.

use super::*;

#[test]
fn a_piece_is_asked_of_by_its_file_and_its_head_and_is_never_the_discard_of_a_file() {
    let piece = hunk_key("src/a.rs", "@@ -3,4 +3,5 @@");
    assert_ne!(piece, hunk_key("src/a.rs", "@@ -30,4 +31,5 @@"), "another piece of the file is another question");
    assert_ne!(piece, hunk_key("src/b.rs", "@@ -3,4 +3,5 @@"), "so is the same head in another file");
    // A file whose name reads like the key is still a file: no name holds the NUL that stands between the two.
    assert_ne!(piece, (Group::Changes, "src/a.rs @@ -3,4 +3,5 @@".to_string()));
    assert_ne!(piece, (Group::Changes, "src/a.rs".to_string()), "and the question of the file's own Discard is another");
}

#[test]
fn the_second_press_on_the_same_piece_reverts_it_and_a_press_on_another_only_asks() {
    let t = Instant::now();
    let after = |millis: u64| t + Duration::from_millis(millis);
    let (first, second) = (hunk_key("a.rs", "@@ -1 +1 @@"), hunk_key("a.rs", "@@ -9 +9 @@"));
    let mut ask: confirm::Confirm<(Group, String)> = confirm::Confirm::default();
    assert!(!ask.press(first.clone(), after(0), false), "the first press asks");
    assert!(!ask.press(first.clone(), after(40), false), "the second click of a double click is not the answer");
    assert!(!ask.press(second.clone(), after(1_000), false), "another piece is a question of its own");
    assert!(!ask.press(first.clone(), after(2_000), false), "and the first question was dropped for it");
    assert!(ask.press(first, after(2_800), false), "the same piece, once the question could be read, is the answer");
    assert_eq!(ask.asked(), None, "it is answered once");
    // A question about a file in between is not an answer about the piece.
    assert!(!ask.press((Group::Changes, "a.rs".to_string()), after(5_000), false));
    assert!(!ask.press(second, after(5_800), false), "the piece is asked, not answered, by a press that follows a question of the file");
}
