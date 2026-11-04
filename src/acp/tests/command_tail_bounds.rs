//! How many lines and letters of what a command has printed are kept as its tail (`fix186` t3, b765): the end of the print, five lines and two thousand letters at
//! most, and nothing that is not a line of it. The rule is `chat::tail_of`; the engine that tells it is `command_tail.rs` and the row that shows it is
//! `window_tests/command_tail.rs`.

use super::*;

#[test]
fn the_tail_is_bounded_by_lines_and_by_letters_and_is_the_end_of_what_was_printed() {
    let lines = |texts: &[&str]| -> Vec<chat::Detail> { texts.iter().map(|text| chat::Detail::Output((*text).to_string())).collect() };
    let words = |tail: &[chat::Detail]| -> Vec<String> {
        tail.iter()
            .map(|detail| match detail {
                chat::Detail::Output(text) => text.clone(),
                other => format!("{other:?}"),
            })
            .collect()
    };
    assert_eq!(words(&chat::tail_of(&lines(&["a", "b", "c"]))), ["a", "b", "c"], "fewer than five are all kept");
    assert_eq!(words(&chat::tail_of(&lines(&["a", "b", "c", "d", "e", "f", "g"]))), ["c", "d", "e", "f", "g"], "the last five of seven");
    // Lines that are not a line of the print are not part of it.
    let mixed = vec![chat::Detail::Output("x".into()), chat::Detail::Left(40), chat::Detail::Output("y".into()), chat::Detail::Exit(2)];
    assert_eq!(words(&chat::tail_of(&mixed)), ["x", "y"]);
    // Two thousand letters is the other bound: the lines that would pass it are left out whole, from the front.
    let long = "z".repeat(900);
    let three = lines(&["first", &long, &long, &long]);
    let kept = chat::tail_of(&three);
    assert_eq!(kept.len(), 2, "two of the long lines fit in 2000 letters and the third does not: {kept:?}");
    assert!(words(&kept).iter().all(|line| line.len() == 900));
    // A line that is alone is kept, however long: the card cuts it.
    let alone = chat::tail_of(&lines(&[&"q".repeat(3000)]));
    assert_eq!(alone.len(), 1);
}
