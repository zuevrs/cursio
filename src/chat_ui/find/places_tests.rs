//! The count of the find is of places and not of rows: an answer that says the words three times has three places, the walk goes through them one by one before it goes on to the next row, and the
//! count says "2 of 7" where the seventh place is the last. An answer whose words cannot be lit one by one (it is very long, or they are only in the address of a link) and every row that is not an
//! answer is one place, lit as a whole row.
use super::*;

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

/// A find that is open over `items`, asking for `words`.
fn asked(items: &[Item], words: &str) -> Find {
    let mut find = Find::default();
    find.open(items);
    find.ask(items, words);
    find
}

/// Where the walk stands: the row that is looked at, which of its places, and what the bar says.
fn standing(find: &Find) -> (Option<usize>, usize, String) {
    (find.item(), find.inner_place(), find.label())
}

/// Three rows that say `needle` in four places: an answer with two, a question with one, and an answer with one.
fn four_places() -> Vec<Item> {
    vec![said("one needle, two needle"), user("a needle"), said("nothing"), said("the last needle")]
}

#[test]
fn an_answer_that_says_the_words_more_than_once_has_a_place_for_each_and_the_count_is_of_places() {
    let items = vec![said("one needle, two needle, three needle"), user("a needle"), said("nothing")];
    let find = asked(&items, "needle");
    assert_eq!((find.count(), find.places()), (2, 4), "two rows say it, in four places");
    assert_eq!(find.label(), "1 of 4");
}

#[test]
fn the_walk_goes_through_the_places_of_an_answer_before_it_goes_on_and_round_to_the_first_place() {
    let items = four_places();
    let mut find = asked(&items, "needle");
    let mut seen = vec![standing(&find)];
    for _ in 0..4 {
        assert!(find.step(true));
        seen.push(standing(&find));
    }
    let at = |row, place, label: &str| (Some(row), place, label.to_string());
    assert_eq!(seen, [at(0, 0, "1 of 4"), at(0, 1, "2 of 4"), at(1, 0, "3 of 4"), at(3, 0, "4 of 4"), at(0, 0, "1 of 4")], "both places of the first answer, then the rows, then round: {seen:?}");
}

#[test]
fn backwards_it_is_the_same_road_the_other_way_and_starts_at_the_last_place() {
    let items = four_places();
    let mut find = asked(&items, "needle");
    let mut seen = Vec::new();
    for _ in 0..4 {
        assert!(find.step(false));
        seen.push(standing(&find));
    }
    let at = |row, place, label: &str| (Some(row), place, label.to_string());
    assert_eq!(seen, [at(3, 0, "4 of 4"), at(1, 0, "3 of 4"), at(0, 1, "2 of 4"), at(0, 0, "1 of 4")], "from the first place round to the last, and back through the places of the first answer: {seen:?}");
}

#[test]
fn an_answer_is_lit_word_by_word_and_a_row_that_is_no_answer_is_lit_as_a_whole() {
    let items = four_places();
    let mut find = asked(&items, "needle");
    assert!(find.step(true));
    // The second place of the first answer is looked at.
    assert_eq!(find.words_of(0), Some(Words { strong: Some(1) }), "the answer that is looked at has the place that is looked at");
    assert_eq!(find.words_of(3), Some(Words { strong: None }), "an answer that is not looked at has its places, none of them stronger");
    assert_eq!(find.words_of(1), None, "a question is lit as a row");
    assert_eq!(find.words_of(2), None, "and an answer that does not say the words has nothing to light");
    assert_eq!((find.row_hit(0), find.row_hit(3)), (None, None), "an answer that is lit word by word has no wash and no ring");
    assert_eq!(find.row_hit(1), Some(Hit::Other), "a question has the wash");
    assert!(find.step(true));
    assert_eq!(find.row_hit(1), Some(Hit::Current), "and the ring where it is the one that is looked at");
}

#[test]
fn the_place_that_is_looked_at_stays_while_the_words_are_typed_on_and_the_answer_still_has_it() {
    let items = vec![said("needles and needle and needle")];
    let mut find = asked(&items, "need");
    assert_eq!(find.places(), 3);
    assert!(find.step(true) && find.step(true));
    assert_eq!(standing(&find), (Some(0), 2, "3 of 3".to_string()));
    find.ask(&items, "needle");
    assert_eq!(standing(&find), (Some(0), 2, "3 of 3".to_string()), "the words are said in as many places, and the one looked at is the same");
    find.ask(&items, "needles");
    assert_eq!(standing(&find), (Some(0), 0, "1 of 1".to_string()), "the words are said in one place now, and it is the one looked at");
}

#[test]
fn the_place_that_is_looked_at_stays_while_the_answer_goes_on_being_written() {
    let mut items = vec![said("needle and needle")];
    let mut find = asked(&items, "needle");
    assert!(find.step(true));
    items[0] = said("needle and needle and a third needle");
    find.refresh(&items);
    assert_eq!((find.places(), find.inner_place(), find.label()), (3, 1, "2 of 3".to_string()), "a place is added after it, and the one that is looked at does not move");
}

#[test]
fn a_word_that_only_the_address_of_a_link_says_is_lit_as_the_whole_row() {
    let items = vec![said("see [the docs](https://example.com/needle) now")];
    let find = asked(&items, "needle");
    assert_eq!((find.count(), find.places()), (1, 1), "the answer says it, in one place");
    assert_eq!(find.words_of(0), None, "but no word of the answer can be lit");
    assert_eq!(find.row_hit(0), Some(Hit::Current), "so the row is");
}

#[test]
fn the_words_of_a_block_of_code_are_counted_by_the_lines_that_are_shown_first() {
    let code: String = (0..300).map(|n| format!("let needle_{n} = {n};\n")).collect();
    let items = vec![said(&format!("```rust\n{code}```"))];
    let find = asked(&items, "needle");
    assert_eq!(find.places(), super::super::code_blocks::CODE_FIRST, "a line behind the way to more is not lit, so it is not a place");
}

#[test]
fn an_answer_too_long_to_be_counted_place_by_place_is_one_place_lit_as_a_row() {
    let items = vec![said(&"needle ".repeat(40_000))];
    let find = asked(&items, "needle");
    assert_eq!((find.count(), find.places()), (1, 1));
    assert_eq!((find.words_of(0), find.row_hit(0)), (None, Some(Hit::Current)));
}

#[test]
fn every_row_that_is_no_answer_is_one_place_however_often_it_says_the_words() {
    let items = vec![Item::Thought("needle needle needle".into()), user("needle needle")];
    let find = asked(&items, "needle");
    assert_eq!((find.count(), find.places()), (2, 2));
}

#[test]
fn the_steps_of_the_plan_come_after_the_places_of_the_rows_in_the_count_and_in_the_walk() {
    let items = vec![said("a needle and a needle"), said("nothing")];
    let mut find = asked(&items, "needle");
    find.plan_lights(vec![0, 2]);
    let mut seen = vec![(find.item(), find.on_plan(), find.label())];
    for _ in 0..4 {
        assert!(find.step(true));
        seen.push((find.item(), find.on_plan(), find.label()));
    }
    assert_eq!(
        seen,
        [
            (Some(0), None, "1 of 4".to_string()),
            (Some(0), None, "2 of 4".to_string()),
            (None, Some(0), "3 of 4".to_string()),
            (None, Some(2), "4 of 4".to_string()),
            (Some(0), None, "1 of 4".to_string()),
        ],
        "the two places of the answer, then the two steps, then round: {seen:?}"
    );
}

#[test]
fn the_find_that_is_shut_lights_no_words() {
    let items = four_places();
    let mut find = asked(&items, "needle");
    assert!(find.words_of(0).is_some());
    find.close();
    assert_eq!((find.words_of(0), find.places()), (None, 0));
}
