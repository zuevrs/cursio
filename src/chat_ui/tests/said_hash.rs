//! The mark of the words of an answer (`words_hash`) is how a cached build of them is known to be of the words that are asked about. It must change when a byte changes anywhere, whatever the
//! length of the answer and wherever its end falls among the steps that it is read in, and be the same when nothing changed.

use crate::chat_ui::code_blocks::words_hash;

fn letters(len: usize) -> String {
    (0..len).map(|n| (b'a' + (n % 26) as u8) as char).collect()
}

#[test]
fn a_byte_that_changes_anywhere_in_the_words_changes_the_mark() {
    for len in [0usize, 1, 7, 8, 9, 31, 32, 33, 40, 63, 64, 65, 100, 1000] {
        let words = letters(len);
        let mark = words_hash(&words, false, false);
        assert_eq!(words_hash(&words.clone(), false, false), mark, "{len} bytes: the same words are the same mark");
        for at in 0..len {
            let mut changed = words.clone().into_bytes();
            changed[at] = if changed[at] == b'z' { b'a' } else { b'z' };
            let changed = String::from_utf8(changed).unwrap();
            assert_ne!(words_hash(&changed, false, false), mark, "{len} bytes: the byte at {at} is in the mark");
        }
    }
}

#[test]
fn words_that_are_longer_by_nothing_and_words_read_another_way_are_other_marks() {
    let words = letters(70);
    let mark = words_hash(&words, false, false);
    assert_ne!(words_hash(&format!("{words}\0"), false, false), mark, "a byte of nothing at the end is a byte");
    assert_ne!(words_hash(&words, true, false), mark, "an answer that is held back is not read as one that is whole");
    assert_ne!(words_hash(&words, false, true), mark, "nor is a long one read as a short");
}

#[test]
fn words_of_the_same_bytes_in_another_order_are_another_mark() {
    let (first, second) = ("a".repeat(8), "b".repeat(8));
    let one = format!("{first}{second}{first}{first}{second}{second}{first}{second}");
    let other = format!("{second}{first}{first}{first}{second}{second}{first}{second}");
    assert_ne!(words_hash(&one, false, false), words_hash(&other, false, false), "two words of a step that change places");
    let (tail_one, tail_other) = (format!("{one}{first}{second}"), format!("{one}{second}{first}"));
    assert_ne!(words_hash(&tail_one, false, false), words_hash(&tail_other, false, false), "two words of the end that change places");
}
