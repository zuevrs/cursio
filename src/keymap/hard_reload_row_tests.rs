//! The row of the Browser's hard reload (b3811). It was a branch in Rename tab's handler, which sent the page a hard reload when the page or its address had the keyboard; it is a command of its own
//! now: a row of the table with the words of the palette, the key that it had, a key context of its own and no chord bound twice in one context.

use super::chord::Chord;
use super::table;
use std::collections::BTreeMap;

#[test]
fn hard_reload_is_a_row_of_its_own_on_the_key_that_rename_tab_answered_with_in_a_browser_and_no_chord_is_bound_twice_in_one_context() {
    let row = table::row_of("hard-reload").expect("the table has a row for the hard reload of a page of the Browser");
    assert_eq!(row.words, "Hard reload");
    assert_eq!(row.default_chords_as(false), ["cmd-shift-r"], "the key that a Browser pane answered with before: Shift-Command-R");
    assert_eq!(row.contexts().collect::<Vec<_>>(), ["Browser"], "heard where a Browser pane has the keyboard, and nowhere else");

    let rename = table::row_of("rename-tab").expect("Rename tab keeps its row");
    assert_eq!(rename.default_chords_as(false), ["cmd-shift-r"], "and keeps its key in every other place");
    assert_eq!(rename.contexts().collect::<Vec<_>>(), ["Workspace"]);

    // The two commands have one chord in two key contexts, of which the deeper wins where the page has the keyboard; what may not be is one chord twice in ONE context.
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
}
