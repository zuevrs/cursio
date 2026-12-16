//! What a selection comes to while the words under it change: an answer that is written while it is selected, or is cut back, and the rows of his words that move, change or go while a pick of one of
//! them is held. What the bar holds is read again from what is selected at every frame, and a pick is let go of when its place no longer holds the message that it was made in (`HisPick::is_in`).

use super::*;

fn pick(text: &str, anchor: usize, cursor: usize) -> HisPick {
    HisPick::new(0, text.to_string().into(), anchor, cursor, false)
}

fn said_by_him(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

/// An answer of the shapes that a selection of it runs over: a line above a list, a block of code with its way in and a blank line, a family of emoji, a letter with its accent apart, and blank lines at the end.
const ANSWER: &str = "Here is the plan:\n\n1. Read the file `main.rs`.\n2. Fix the loop:\n\n```rust\nfor i in 0..3 {\n    println!(\"{i}\");\n\n}\n```\n\nThe team \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} says cafe\u{301} is open.\n\n";

/// The places of `ANSWER` where a selection may begin: the start, inside a word, the blank lines above a list, the line of a fence, a way in, a family of emoji, a letter that has its accent apart.
fn starts() -> Vec<usize> {
    let at = |mark: &str| ANSWER.find(mark).expect("the answer has it");
    vec![0, at("plan") + 2, at("\n\n1."), at("```rust"), at("    println"), at("\u{1f468}"), at("cafe\u{301}")]
}

/// The places of `ANSWER` that its text can be cut at.
fn places() -> Vec<usize> {
    ANSWER.char_indices().map(|(at, _)| at).chain([ANSWER.len()]).collect()
}

/// Checks what the bar gives for the words `live` that are selected at this moment: none for blanks alone; otherwise the words between the blanks to the byte, in one piece of what is selected, with its two ends
/// at the edges of letters of what is selected now (a letter that a chunk of the answer has cut in two is whole in the next chunk, and is not the bar's to mend).
fn check(live: &str, at: &str) {
    match words(live) {
        None => assert!(live.trim().is_empty(), "{at}: words that were selected, none left of {live:?}"),
        Some(kept) => {
            assert_eq!(kept.trim(), live.trim(), "{at}: the words between the blanks are all kept");
            let place = live.match_indices(kept.as_str()).map(|(place, _)| place).find(|place| place + kept.len() >= live.trim_end().len());
            let place = place.unwrap_or_else(|| panic!("{at}: {kept:?} is not a part of {live:?}"));
            assert!(crate::graphemes::is_edge(live, place) && crate::graphemes::is_edge(live, place + kept.len()), "{at}: {kept:?} is cut inside a letter of {live:?}");
        }
    }
}

#[test]
fn an_answer_that_is_written_while_it_is_selected_gives_the_words_that_have_come_at_every_letter_of_it() {
    for start in starts() {
        let mut core = String::new();
        for end in places().into_iter().filter(|end| *end >= start) {
            let live = &ANSWER[start..end];
            check(live, &format!("from {start} to {end}"));
            // What has come is only added to: the words of one moment begin the words of the next.
            assert!(live.trim().starts_with(core.as_str()), "from {start} to {end}: the words went back");
            core = live.trim().to_string();
        }
    }
}

#[test]
fn an_answer_that_comes_in_chunks_ends_as_the_whole_answer_does_whatever_the_size_of_the_chunks() {
    for chunk in [1_usize, 3, 7, 40, 1000] {
        for start in starts() {
            let mut live = String::new();
            let mut at = start;
            while at < ANSWER.len() {
                let mut end = (at + chunk).min(ANSWER.len());
                while !ANSWER.is_char_boundary(end) {
                    end += 1;
                }
                live.push_str(&ANSWER[at..end]);
                check(&live, &format!("chunks of {chunk} from {start}, at {end}"));
                at = end;
            }
            assert_eq!(words(&live), words(&ANSWER[start..]), "chunks of {chunk} from {start}");
        }
    }
}

#[test]
fn an_answer_that_is_cut_back_while_it_is_selected_gives_the_words_that_are_left() {
    for start in starts() {
        for end in places().into_iter().filter(|end| *end >= start).rev() {
            check(&ANSWER[start..end], &format!("cut back to {end}, from {start}"));
        }
        assert_eq!(words(&ANSWER[start..start]), None, "nothing left, nothing to copy");
    }
    // The front is cut as well: the part of the answer that stood above the selection goes.
    for start in places() {
        check(&ANSWER[start..], &format!("from {start} to the end"));
    }
}

#[test]
fn blanks_that_come_after_the_words_change_nothing_of_them_and_a_second_line_brings_the_way_in_of_the_first() {
    assert_eq!(words("  forty-two").as_deref(), Some("forty-two"));
    for more in ["\n", "\n\n", "\n   ", " \u{2003}\u{2003}", "\r\n"] {
        assert_eq!(words(&format!("  forty-two{more}")).as_deref(), Some("forty-two"), "{more:?} after the words");
    }
    // Over a second line the first line is copied as it stood, with the way in that it was picked with.
    assert_eq!(words("  forty-two\n  and one").as_deref(), Some("  forty-two\n  and one"));
}

#[test]
fn endpoints_that_a_longer_text_gave_are_held_inside_the_shorter_text_that_took_its_place() {
    let long = "A message of his that is written at some length, with a caf\u{e9} and a family \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} in it.\n\nAnd a second paragraph.";
    let places: Vec<usize> = long.char_indices().map(|(at, _)| at).chain([long.len()]).collect();
    for short in ["", "x", "caf\u{e9}", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}", "e\u{301}e\u{301}", "line\r\nbreak", "ten bytes."] {
        for &anchor in places.iter().step_by(3) {
            for &cursor in places.iter().step_by(5) {
                let held = pick(short, anchor, cursor);
                let range = held.range();
                assert!(range.start <= range.end && range.end <= short.len(), "{short:?}: {range:?} from {anchor} to {cursor}");
                // A press that has not moved is a caret and selects nothing, wherever it stands; what is selected is made of whole letters.
                let caret = anchor.min(short.len()) == cursor.min(short.len());
                assert!(
                    (caret && range.is_empty()) || (crate::graphemes::is_edge(short, range.start) && crate::graphemes::is_edge(short, range.end)),
                    "{short:?}: {range:?} from {anchor} to {cursor} is cut inside a letter"
                );
                assert_eq!(held.words(), &short[range], "{short:?} from {anchor} to {cursor}");
            }
        }
    }
}

/// The Thread as it was when the pick was made: the message that it was made in is the third row (`ix` 2).
fn thread() -> Vec<Item> {
    vec![said_by_him("fix the build"), Item::Said("It builds.".into()), said_by_him("run the tests, all of them"), Item::Said("They pass.".into())]
}

#[test]
fn a_pick_is_let_go_of_when_its_row_is_gone_has_moved_or_is_made_into_another() {
    let held = pick("run the tests, all of them", 4, 7);
    let items = thread();
    assert!(held.is_in(items.get(2)), "the Thread as it was");
    // The row above it went: its place holds the row that was under it.
    let mut without_above = items.clone();
    without_above.remove(1);
    assert!(!held.is_in(without_above.get(2)), "an answer came up into its place");
    // Both rows above it went: the place is nothing.
    let mut shorter = items.clone();
    shorter.drain(..2);
    assert!(!held.is_in(shorter.get(2)), "nothing is at the place any more");
    // A row came in above it.
    let mut longer = items.clone();
    longer.insert(1, said_by_him("and then"));
    assert!(!held.is_in(longer.get(2)), "an answer is in its place");
    longer.insert(1, said_by_him("and then"));
    assert!(!held.is_in(longer.get(2)), "a message that is another is in its place");
    // The row itself went, and the Thread was cut to the rows above it.
    let mut gone = items.clone();
    gone.remove(2);
    assert!(!held.is_in(gone.get(2)), "an answer is in its place");
    gone.truncate(2);
    assert!(!held.is_in(gone.get(2)), "and then nothing");
    // The message has other words at its end now, or fewer; the Thread was swapped for another's.
    assert!(!held.is_in(Some(&said_by_him("run the tests, all of them, twice"))));
    assert!(!held.is_in(Some(&said_by_him("run the tests, all of"))));
    assert!(!held.is_in(Some(&said_by_him("deploy it"))));
    // It is not a message of his any more: a note, a thought.
    assert!(!held.is_in(Some(&Item::Note { text: "run the tests, all of them".into(), bad: false })));
    assert!(!held.is_in(Some(&Item::Thought("run the tests, all of them".into()))));
}
