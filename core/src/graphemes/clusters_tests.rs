//! `clusters`: the pieces of a text that `fold` puts in the one form one at a time, so that a stretch of the folded text is always a whole cluster
//! of the original (a family of emoji, a flag and a letter with its marks are each one piece).
use super::*;

const FAMILY: &str = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
const FLAG: &str = "\u{1f1f7}\u{1f1fa}";

#[test]
fn a_family_a_flag_and_a_letter_with_its_marks_are_one_piece_each() {
    let text = format!("a{FAMILY}b{FLAG}e\u{301}\u{323}z");
    let pieces: Vec<&str> = clusters(&text).map(|(_, piece)| piece).collect();
    assert_eq!(pieces, ["a", FAMILY, "b", FLAG, "e\u{301}\u{323}", "z"]);
}

#[test]
fn every_piece_begins_where_the_one_before_it_ended_and_together_they_are_the_text() {
    for text in ["", "plain", "\u{438}\u{306}\u{43e}\u{301}", "x\u{301}", "\u{301}", "\r\n", "\u{1112}\u{1161}\u{11ab}\u{1100}\u{116e}\u{11a8}"] {
        let mut next = 0;
        for (at, piece) in clusters(text) {
            assert_eq!(at, next, "{text:?}: a piece begins where the one before it ended");
            assert!(!piece.is_empty(), "{text:?}: no piece is empty");
            next = at + piece.len();
        }
        assert_eq!(next, text.len(), "{text:?}: the pieces are the whole text");
    }
}
