//! What the find of a file looks for and where it goes (`find.rs`, b3562): the places that say the words under the three switches, the look that goes on and
//! back round the ends, where it stays when the words change, and the count. No window.

use super::*;
use crate::find_kit::Options;

fn rows(text: &str) -> Vec<Row> {
    text.lines().map(|line| Row { text: line.to_string().into(), parts: Vec::new() }).collect()
}

fn at(found: &Found) -> Vec<(usize, Range<usize>)> {
    found.hits.iter().map(|hit| (hit.line, hit.bytes.clone())).collect()
}

#[test]
fn the_words_are_found_where_a_line_says_them_as_often_as_it_does_and_capitals_do_not_count() {
    let text = rows("Foo and foo\nnothing\nfoofoo");
    let found = look(&text, "foo", Options::default());
    assert_eq!(at(&found), vec![(0, 0..3), (0, 8..11), (2, 0..3), (2, 3..6)]);
    assert!(!found.invalid && !found.more);
    assert_eq!(look(&text, "", Options::default()), Found::default(), "nothing asked finds nothing");
}

#[test]
fn the_three_switches_read_the_words_as_the_find_bars_of_a_terminal_and_a_thread_do() {
    let text = rows("Foo foo foobar\nfoo_bar foo.");
    let case = Options { case: true, ..Options::default() };
    assert_eq!(at(&look(&text, "foo", case)), vec![(0, 4..7), (0, 8..11), (1, 0..3), (1, 8..11)], "a capital is not its small letter");
    let word = Options { word: true, ..Options::default() };
    // `foo` stands by itself at the start of the first line, in its second word, and before the dot of the last; not in `foobar` nor in `foo_bar`.
    assert_eq!(at(&look(&text, "foo", word)), vec![(0, 0..3), (0, 4..7), (1, 8..11)]);
    let pattern = Options { regex: true, ..Options::default() };
    assert_eq!(at(&look(&rows("fooo f fo"), "fo+", pattern)), vec![(0, 0..4), (0, 7..9)]);
    let broken = look(&text, "(", pattern);
    assert!(broken.invalid && broken.hits.is_empty(), "words that are no pattern find nothing and say so");
    assert_eq!(at(&look(&rows("a.b axb"), "a.b", Options::default())), vec![(0, 0..3)], "with the switch off a dot is a dot");
    assert!(look(&text, "x*", pattern).hits.is_empty(), "a match with nothing in it is no match");
}

#[test]
fn a_place_is_the_bytes_of_the_line_on_the_edges_of_letters() {
    let text = rows("héllo wörld HÉLLO");
    let found = look(&text, "héllo", Options::default());
    assert_eq!(at(&found), vec![(0, 0..6), (0, 14..20)], "the accents take two bytes, and capitals with accents are their small letters");
    assert!(text[0].text.is_char_boundary(found.hits[1].bytes.start) && text[0].text.is_char_boundary(found.hits[1].bytes.end));
}

#[test]
fn a_file_with_more_places_than_are_kept_keeps_the_first_ones_and_says_there_are_more() {
    let text = rows(&"a\n".repeat(MOST + 50));
    let found = look(&text, "a", Options::default());
    assert_eq!(found.hits.len(), MOST);
    assert!(found.more);
    assert_eq!(label("a", &found, Some(0)), "1 of 10000+");
}

#[test]
fn the_look_goes_on_and_back_and_comes_round_at_the_ends() {
    assert_eq!(step(0, None, true), None);
    assert_eq!(step(3, None, true), Some(0));
    assert_eq!(step(3, None, false), Some(2));
    assert_eq!(step(3, Some(0), true), Some(1));
    assert_eq!(step(3, Some(2), true), Some(0), "after the last it is the first");
    assert_eq!(step(3, Some(0), false), Some(2), "before the first it is the last");
    assert_eq!(step(3, Some(1), false), Some(0));
    assert_eq!(step(3, Some(9), true), Some(0), "a look that stood past the end, the places being fewer now, is taken for the last");
    assert_eq!(step(1, Some(0), true), Some(0));
}

#[test]
fn the_look_stays_at_the_same_place_while_the_words_still_say_it_and_goes_to_the_next_when_they_do_not() {
    let hit = |line: usize, bytes: Range<usize>| Hit { line, bytes };
    let hits = vec![hit(0, 3..5), hit(2, 0..2), hit(5, 1..3)];
    assert_eq!(keep(&hits, Some((2, 0))), Some(1), "the same place");
    assert_eq!(keep(&hits, Some((2, 1))), Some(2), "the place it stood in is gone: the next one");
    assert_eq!(keep(&hits, Some((1, 0))), Some(1), "from a line that has none: the first place after it");
    assert_eq!(keep(&hits, Some((9, 0))), Some(0), "every place lies before it: round to the first");
    assert_eq!(keep(&hits, None), Some(0));
    assert_eq!(keep(&[], Some((0, 0))), None);
}

#[test]
fn the_places_of_a_line_come_with_the_one_that_is_looked_at() {
    let found = look(&rows("ab ab\nxx\nab"), "ab", Options::default());
    assert_eq!(on_line(&found, Some(1), 0).collect::<Vec<_>>(), vec![(0..2, false), (3..5, true)]);
    assert_eq!(on_line(&found, Some(1), 1).count(), 0, "a line with none");
    assert_eq!(on_line(&found, Some(2), 2).collect::<Vec<_>>(), vec![(0..2, true)]);
    assert_eq!(on_line(&found, None, 0).collect::<Vec<_>>(), vec![(0..2, false), (3..5, false)], "with none looked at, none is the one");
}

#[test]
fn the_count_says_what_the_bars_of_a_thread_and_a_terminal_say() {
    let text = rows("one\ntwo\none");
    let found = look(&text, "one", Options::default());
    assert_eq!(label("one", &found, Some(1)), "2 of 2");
    assert_eq!(label("zzz", &look(&text, "zzz", Options::default()), None), "No matches");
    assert_eq!(label("(", &look(&text, "(", Options { regex: true, ..Options::default() }), None), "Invalid pattern");
    assert_eq!(label("", &Found::default(), None), "", "nothing asked says nothing");
}
