//! A thought that is changed to others of the same length is another row (`rows::signature`, b6036): hashed by its length alone, the row of the old words stayed as it was measured, and the
//! Find that is told of the first and the last row by the same count of letters kept looking at the old words.
use super::*;

#[test]
fn two_thoughts_of_the_same_length_and_other_words_have_two_signatures() {
    let thought = |words: &str| signature(&Item::Thought(words.into()));
    assert_ne!(thought("Mapping the loader"), thought("Mapping the parser"), "other words of the same length");
    assert_ne!(thought("a"), thought("b"), "one letter for another");
    assert_ne!(thought("one"), thought("one more"), "another length is another row, as it was");
    assert_eq!(thought("Mapping the loader"), thought("Mapping the loader"), "the same words are the same row");
}
