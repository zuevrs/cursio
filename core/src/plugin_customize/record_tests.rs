//! The note that a copy keeps of where it came from and of the choice that the person had: kept whole, read back, and never able to name a file that is not its own.

use super::record::{Session, all, folder, forget, load, save};
use crate::testkit::scratch::Scratch;
use std::fs;

fn session(copy: &str, from: &str, background: &str) -> Session {
    Session { copy: copy.to_string(), from: from.to_string(), background: background.to_string(), made: 7 }
}

#[test]
fn a_note_is_read_back_as_it_was_kept_and_taken_away_with_the_copy() {
    let data = Scratch::new("customize-note");
    data.create();
    let note = session("demo-copy", "demo", "demo/dawn");
    assert_eq!(load(&data, "demo-copy"), None, "there is none before it is kept");
    save(&data, &note).expect("the note is kept");
    assert_eq!(load(&data, "demo-copy"), Some(note.clone()));
    let again = Session { background: "off".to_string(), ..note.clone() };
    save(&data, &again).expect("a second note takes the place of the first");
    assert_eq!(load(&data, "demo-copy"), Some(again), "one note for a copy");
    forget(&data, "demo-copy");
    assert_eq!(load(&data, "demo-copy"), None);
    forget(&data, "demo-copy");
}

#[test]
fn a_note_that_was_cut_short_or_is_another_copys_is_no_note_and_the_list_skips_it() {
    let data = Scratch::new("customize-notes");
    data.create();
    save(&data, &session("b-copy", "b", "glyphs")).expect("a note");
    save(&data, &session("a-copy", "a", "glyphs")).expect("a note");
    fs::write(folder(&data).join("cut-copy.json"), "{\"copy\": \"cut-copy\", \"fr").expect("a note cut short by a stop");
    let other = serde_json::to_vec(&session("someone-else", "x", "glyphs")).expect("a note");
    fs::write(folder(&data).join("liar-copy.json"), other).expect("a note that names another copy");
    fs::write(folder(&data).join("README.txt"), "not a note").expect("a file that is no note");
    assert_eq!(load(&data, "cut-copy"), None, "the copy is a plugin as any other, with no note");
    assert_eq!(load(&data, "liar-copy"), None, "a note says its own copy");
    let copies: Vec<String> = all(&data).into_iter().map(|note| note.copy).collect();
    assert_eq!(copies, ["a-copy", "b-copy"], "in the order of the ids, and only the notes that read");
}

#[test]
fn a_note_is_only_ever_a_file_of_its_own_folder_whatever_name_it_is_asked_for() {
    let data = Scratch::new("customize-note-names");
    data.create();
    let outside = data.join("outside.json");
    fs::write(&outside, serde_json::to_vec(&session("x", "y", "glyphs")).expect("a note")).expect("a file beside the folder");
    for name in ["../outside", "..", "a/b", "", "Upper", "with space", "x\u{0}y"] {
        assert_eq!(load(&data, name), None, "{name:?}");
        assert!(save(&data, &session(name, "demo", "glyphs")).is_err(), "{name:?}");
        forget(&data, name);
    }
    assert!(outside.is_file(), "nothing outside the folder of the notes was touched");
}
