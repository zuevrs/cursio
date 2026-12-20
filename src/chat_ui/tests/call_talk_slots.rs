//! The words of a spoken call that a line stands for (`ChatLog::call_talk`, `call_fold.rs`) have no row in the list, and they are nothing to the rest: the rows round them are set as they would be had the
//! words never been said, and a list that is set from the turn that came last is the one that is set whole. The window that shows it is `window_tests/call_fold.rs`.

use super::*;

fn said_by_voice(words: &str) -> Item {
    Item::User { text: words.into(), queued: false, files: Vec::new() }
}

fn answer(words: &str) -> Item {
    Item::Said(words.into())
}

fn end_of_turn() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 7 }
}

/// Three turns: one that was written, one that was said by voice, and one that was written after it. The words of the spoken turn are the items 3 and 4.
fn three_turns() -> Vec<Item> {
    vec![
        said_by_voice("fix the build"),
        answer("It is fixed."),
        end_of_turn(),
        said_by_voice("run the tests"),
        answer("All green."),
        end_of_turn(),
        said_by_voice("and the docs"),
        answer("Written."),
        end_of_turn(),
    ]
}

fn set_with_talk(items: &[Item], talk: &[usize], from: usize, prev: &[Slot]) -> Vec<Slot> {
    slots_hiding_talk(HideCalls::Nothing, Thoughts::On, Calls::Every, 0, items, &[], &chat_tools::Tree::of(items), talk, from, prev, None)
}

/// What a row looks like to the ones round it: everything of the slot but the number of its turn, which counts the items before it.
fn looks(slots: &[Slot]) -> Vec<Slot> {
    slots.iter().map(|slot| Slot { turn: 0, ..*slot }).collect()
}

#[test]
fn the_words_that_a_line_stands_for_have_no_row_and_the_rows_round_them_are_as_they_would_be_without_them() {
    let items = three_turns();
    let talk = [3, 4];
    let with = set_with_talk(&items, &talk, 0, &[]);
    for at in talk {
        assert_eq!(with[at].shown, Shown::Hidden, "item {at} is behind the line");
    }
    assert!((0..items.len()).filter(|at| !talk.contains(at)).all(|at| with[at].shown != Shown::Hidden), "every other item has its row");
    let kept: Vec<Item> = items.iter().enumerate().filter(|(at, _)| !talk.contains(at)).map(|(_, item)| item.clone()).collect();
    let without = set_with_talk(&kept, &[], 0, &[]);
    let seen: Vec<Slot> = looks(&with).into_iter().enumerate().filter(|(at, _)| !talk.contains(at)).map(|(_, slot)| slot).collect();
    assert_eq!(seen, looks(&without), "the room, the heads and the lines of the rows that stay are what they are with no such words in the Thread");
}

#[test]
fn a_list_set_from_the_last_turn_is_the_list_set_whole_where_the_same_words_are_left_out() {
    let items = three_turns();
    // The list was set over the first two turns, the second of them spoken; then a third turn came, spoken as well. The list is set again from the turn that was last, as `sync` does it.
    let base = set_with_talk(&items[..6], &[3, 4], 0, &[]);
    let mut more = items[..6].to_vec();
    more.extend([said_by_voice("and by voice again"), answer("Done."), end_of_turn()]);
    let talk = [3, 4, 6, 7];
    let from_the_turn = set_with_talk(&more, &talk, 3, &base[..3]);
    assert_eq!(from_the_turn, set_with_talk(&more, &talk, 0, &[]), "the turns before the last are as they were");
    assert!(talk.iter().all(|&at| from_the_turn[at].shown == Shown::Hidden), "and the words of both calls are behind their lines");
}

#[test]
fn nothing_is_left_out_where_no_words_are_asked_for() {
    let items = three_turns();
    let slots = set_with_talk(&items, &[], 0, &[]);
    assert!(slots.iter().all(|slot| slot.shown != Shown::Hidden), "a Thread with no spoken call has every row");
}
