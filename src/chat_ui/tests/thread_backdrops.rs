//! The backgrounds of an empty Thread that are Cursio's own (`chat_ui::backdrops`): the list that the row of Settings is made from and the words of the file, and what a saved choice of a
//! background that is gone draws. The three small pictures that the window used to draw itself (Aurora, Dot grid, Dusk) are not here any more; the scenes of the plugins are in `thread_scene_entries`.

use crate::chat_ui::backdrops::{self, Draw, LIST};
use crate::config::ThreadBackground;

#[test]
fn the_list_has_an_entry_for_each_word_of_the_setting_and_the_words_are_the_files() {
    assert_eq!(LIST.len(), 2, "the field and the plain ground: what the card of a Thread calls `No theme`");
    let words = ["glyphs", "off"];
    assert_eq!(LIST.iter().map(|entry| &*entry.key).collect::<Vec<_>>(), words, "the order of the row");
    for entry in &LIST {
        // MENDED to the new fact (rule 8): the key of an entry is an owned-or-borrowed string, and the setting that picks it is read from the key.
        assert_eq!(entry.setting().word(), entry.key, "the key of an entry is the word that the file has for its setting");
        assert_eq!(backdrops::of(entry.setting()).key, entry.key, "and the entry is found by its setting");
        let read = crate::config::Config::parse(&format!("thread_background = \"{}\"", entry.key)).expect("the file's word is read");
        assert_eq!(read.thread_background, entry.setting(), "{}: the word is read as the entry's setting", entry.key);
        let label = entry.label();
        assert!(!label.is_empty() && label.chars().count() <= 12, "{}: a name that stands in a chip: {label:?}", entry.key);
    }
    let mut names: Vec<String> = LIST.iter().map(|entry| entry.label().to_string()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), LIST.len(), "no two entries have one name");
    assert!(matches!(LIST[0].draw, Draw::Field) && LIST[0].setting() == ThreadBackground::default(), "the first is the field, which a file that says nothing gets");
    assert!(matches!(LIST[1].draw, Draw::Nothing), "the second draws nothing");
    assert!(crate::config::Config::parse("thread_background = \"plasma\"").is_err(), "a word that is not one is refused by the strict reader");
    assert_eq!(backdrops::all().len(), LIST.len(), "with no plugin that gives a scene the list is the two");
}

#[test]
fn a_saved_choice_of_a_background_that_is_gone_draws_the_field_and_no_fault_is_told() {
    // The words of the three small pictures that the window used to draw itself, and the key of a scene that no plugin gives now (a scene that was cut from a set, or a plugin that was taken away).
    for word in ["aurora", "dots", "dusk", "project-grounds/dusk", "open-scenes/classic-copy"] {
        let setting = ThreadBackground::from_word(word).unwrap_or_else(|| panic!("{word}: a word that a file may still hold is read, not refused"));
        let drawn = backdrops::of(&setting);
        assert_eq!(drawn.key, LIST[0].key, "{word}: the entry that is drawn is the field of letters, the default");
        assert!(matches!(drawn.draw, Draw::Field), "{word}: and it draws the field");
    }
    let held = crate::config::Config::parse("thread_background = \"project-grounds/dusk\"").expect("a key that finds no scene is kept as it was written, with no fault");
    assert_eq!(held.thread_background.word(), "project-grounds/dusk", "the file keeps the choice for the day its plugin is there");
}
