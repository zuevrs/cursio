//! What a selection comes to for the shapes of text that people write and paste: code with its way in, a letter written with its mark apart, a word of a script that writes its vowels as marks, a
//! flag and a family of emoji. What is copied is what was selected: nothing of a letter is left behind and nothing of a block of code is moved.

use super::*;

fn pick(text: &str, anchor: usize, cursor: usize) -> HisPick {
    HisPick { ix: 0, text: text.to_string().into(), anchor, cursor, held: false }
}

#[test]
fn lines_of_code_that_were_picked_from_the_start_of_the_first_keep_the_way_in_of_every_line() {
    assert_eq!(words("    if ready:\n        go()\n").as_deref(), Some("    if ready:\n        go()"), "the lines come back as they stood, less the end of the last");
    assert_eq!(words("\n\n  a\n    b").as_deref(), Some("  a\n    b"), "the blank lines above the first word go and its own way in stays");
    assert_eq!(words("   one phrase  ").as_deref(), Some("one phrase"), "a phrase that was picked is its words alone");
    assert_eq!(words("  one\n  two\u{2003}\u{2003}").as_deref(), Some("  one\n  two"), "the room at the end of his box is not copied");
}

#[test]
fn a_double_press_takes_a_letter_with_its_marks_and_a_word_whose_vowels_are_marks_whole() {
    // `e` and an acute accent written apart (six bytes with the three letters before them).
    let text = "cafe\u{301} au lait";
    assert_eq!(word_at(text, 1), (0, 6), "the accent is a part of the word");
    assert_eq!(word_at(text, 3), (0, 6), "from the letter that wears it too");
    assert_eq!(word_at(text, 4), (0, 6), "and from between the letter and its mark");
    // Hindi: the sign that joins two letters and the vowel signs are marks; the word is eighteen bytes and the next one begins at nineteen.
    let hindi = "\u{928}\u{92e}\u{938}\u{94d}\u{924}\u{947} \u{926}\u{941}\u{928}\u{93f}\u{92f}\u{93e}";
    assert_eq!(word_at(hindi, 0), (0, 18), "the first word, with its signs");
    assert_eq!(word_at(hindi, 22), (19, 37), "a place between a letter and its vowel sign is the second word's");
}

#[test]
fn a_family_of_emoji_and_a_flag_are_each_one_thing_to_a_double_press() {
    // "hi " is three bytes, the family eighteen (three people and two joiners), the flag eight.
    let family = "hi \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} yo";
    assert_eq!(word_at(family, 7), (3, 21), "a place in the middle of the family is the family");
    assert_eq!(word_at(family, 0), (0, 2), "and the word before it is the word");
    let flag = "a\u{1f1f7}\u{1f1fa}b";
    assert_eq!(word_at(flag, 5), (1, 9), "the two halves of a flag are one thing");
}

#[test]
fn a_double_press_in_a_line_of_a_megabyte_of_flags_reads_the_line_once_and_gives_it_whole() {
    // A cluster is found from its left, and a flag only by counting the halves before it: a walk back from the press, one cluster at a time,
    // would count them again at every step and freeze the window on a line like this.
    let line = "\u{1f1f7}\u{1f1fa}".repeat(125_000);
    assert_eq!(line.len(), 1_000_000);
    assert_eq!(word_at(&line, 500_000), (0, line.len()), "one run of one kind is one word");
    assert_eq!(word_at(&line, line.len()), (0, line.len()), "and the end of the line is in it");
}

#[test]
fn a_drag_in_his_words_takes_a_whole_letter_a_whole_flag_and_never_half_of_either() {
    // The end of the drag is between `e` and its accent: the accent comes with the letter.
    assert_eq!(pick("cafe\u{301}", 0, 4).words(), "cafe\u{301}");
    // The two ends are inside a flag: both halves are taken.
    assert_eq!(pick("a\u{1f1f7}\u{1f1fa}b", 1, 5).words(), "\u{1f1f7}\u{1f1fa}");
    // A press that did not move is no selection, wherever it stood.
    assert_eq!(pick("cafe\u{301}", 4, 4).range(), 4..4);
    assert_eq!(pick("a\u{1f1f7}\u{1f1fa}b", 5, 5).words(), "");
}

#[test]
fn a_pick_is_in_a_message_of_his_that_still_ends_in_its_words_and_in_no_other_thing() {
    let said_by_him = |text: &str| Item::User { text: text.into(), queued: false, files: Vec::new() };
    let held = pick("fix the build", 0, 3);
    assert!(held.is_in(Some(&said_by_him("fix the build"))));
    assert!(held.is_in(Some(&said_by_him("fix the build\n\n"))), "the room at the end of his box is no part of his words");
    assert!(held.is_in(Some(&said_by_him("Brief: fix the build"))), "a helper's opening is the message less its mark, which is the end of it");
    // The place of the pick holds something else after the Thread was swapped for another's.
    assert!(!held.is_in(Some(&said_by_him("run the tests"))), "another message of his at that place");
    assert!(!held.is_in(Some(&Item::Said("fix the build".into()))), "what the agent said is not a message of his");
    assert!(!held.is_in(None), "nothing at that place");
}
