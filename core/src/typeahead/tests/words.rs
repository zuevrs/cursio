//! The words of the hint, pinned: where a suggestion came from, and where the cap goes (the keys it tells are `keymap::typeahead_keys`).

use crate::typeahead::{words, Why};

#[test]
fn the_hint_says_where_it_came_from_in_plain_words() {
    assert_eq!(words::origin(&Why::Folder { times: 1 }), "From this folder, once");
    assert_eq!(words::origin(&Why::Folder { times: 2 }), "From this folder, 2 times");
    assert_eq!(words::origin(&Why::Folder { times: 12 }), "From this folder, 12 times");
    assert_eq!(words::origin(&Why::History), "From your history");
}

#[test]
fn the_cap_and_its_word_go_after_the_text_and_give_way_to_a_narrow_room() {
    use crate::typeahead::cap::{place, Cap};
    // Text that ends at cell 20, with room to 80: the cap two cells on, the word a cell after the cap.
    assert_eq!(place(20, 80), Some(Cap { col: 22, word: Some(25) }));
    assert_eq!(place(20, 80).unwrap().end(), 31);
    // The word goes first: it needs 6 more cells after one of room, and the cap alone needs two.
    assert_eq!(place(20, 30), Some(Cap { col: 22, word: None }));
    assert_eq!(place(20, 31), Some(Cap { col: 22, word: Some(25) }));
    assert_eq!(place(20, 24), Some(Cap { col: 22, word: None }));
    assert_eq!(place(20, 24).unwrap().end(), 24);
    // Then the cap: with less than two cells and two more of room there is none, and nothing of it is drawn over a prompt.
    assert_eq!(place(20, 23), None);
    assert_eq!(place(20, 20), None);
}
