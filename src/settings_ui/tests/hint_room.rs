//! The room that the words of a row keep beside its control in a narrow window (`calm::hint_room`): enough for the hint of the row in two lines, so that the hint is told whole and a wide control goes
//! under the words instead of cutting it.

use super::*;

#[test]
fn a_hint_asks_for_more_room_as_it_is_longer_and_never_less_than_a_title_or_more_than_the_most() {
    let mut before = 0.0_f32;
    for chars in 0..=calm::HINT_CHARS_MOST {
        let room = calm::hint_room(chars);
        assert!(room >= before, "{chars} letters ask for {room}, and one letter fewer asked for {before}");
        assert!(room >= ROW_WORDS_LEAST, "{chars} letters: the words keep at least what every row's title keeps");
        before = room;
    }
    // A hint that is as long as the rule lets one be is not cut by the most: it asks for what two lines of it need, which is below the most.
    assert!(calm::hint_room(calm::HINT_CHARS_MOST) < calm::hint_room(usize::MAX), "the longest hint of the rule is not at the ceiling");
    assert_eq!(calm::hint_room(usize::MAX), calm::hint_room(10_000), "a text beyond the rule is held at the most");
}
