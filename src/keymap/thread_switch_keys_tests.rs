//! The three keys of the field of a Thread that switch what the footer shows: Option-P the next model, Option-T the next level of how much it thinks, Option-O fast mode. Each is a row of the
//! table in the key context of the Thread, so a person can give it another chord on the Keyboard page, and a PC has none until they do (a letter with Alt alone is a key that a program in a pane
//! uses there).

use super::chord::Chord;
use super::table;
use std::collections::BTreeMap;

const ROWS: [(&str, &str); 3] = [("thread-next-model", "alt-p"), ("thread-next-thinking", "alt-t"), ("thread-switch-fast", "alt-o")];

#[test]
fn each_key_is_a_row_of_the_thread_that_a_person_can_move_and_a_pc_has_none_until_they_do() {
    for (id, chord) in ROWS {
        let row = table::row_of(id).unwrap_or_else(|| panic!("{id} is a row of the table"));
        assert_eq!(row.default_chords_as(false), [chord], "{id}: the Option key of the Mac");
        assert_eq!(row.contexts().collect::<Vec<_>>(), ["Chat"], "{id}: heard where a Thread has the keyboard and nowhere else");
        assert!(row.rebindable, "{id}: the Keyboard page changes it");
        assert!(row.default_chords_as(true).is_empty(), "{id}: no key on a PC until a person gives one");
    }
}

#[test]
fn none_of_the_three_chords_is_bound_twice_in_one_context() {
    let mut bound: BTreeMap<(&str, String), &str> = BTreeMap::new();
    for row in table::all() {
        for bind in row.binds {
            for chord in bind.chords {
                let key = (bind.context, Chord::parse(chord).expect("a chord of the table").unparse());
                if let Some(other) = bound.insert(key.clone(), row.id) {
                    assert_eq!(other, row.id, "{} is bound twice in the context {:?}: {other} and {}", key.1, key.0, row.id);
                }
            }
        }
    }
    for (id, chord) in ROWS {
        let chord = Chord::parse(chord).expect("a chord of the table").unparse();
        assert_eq!(bound.get(&("Chat", chord.clone())).copied(), Some(id), "{chord} is {id}'s in the Thread");
    }
}
