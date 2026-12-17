//! What a start leaves on disk: a copy that is a plugin of its own with a note and a draft that points at it alone, the original as it was, nothing left half-made, and a new look under the first free name.

use super::record;
use super::start::{change, new_look};
use super::support::{Kind, home, plugin, snapshot};
use std::fs;

#[test]
fn a_change_makes_the_copy_keeps_the_note_and_writes_a_draft_for_the_copy_alone() {
    let home = home("start-change");
    let original = plugin(&home.places.plugins_dir, "demo", Kind::Luau("-- code\n"), &[("dawn", "img/dawn.png")]);
    let before = snapshot(&original);

    let started = change(&home.places, &original, "demo", "Demo", "off").expect("a copy is made");
    assert_eq!((started.id.as_str(), started.name.as_str()), ("demo-copy", "Demo (copy)"));
    assert_eq!(started.dir, home.places.plugins_dir.join("demo-copy"));
    assert!(started.dir.join("plugin.toml").is_file(), "the copy is a plugin");

    let note = record::load(&home.places.data_dir, "demo-copy").expect("the note is kept");
    assert_eq!((note.from.as_str(), note.background.as_str()), ("demo", "off"), "what the person had is in the note");

    assert!(started.draft.contains(&started.dir.display().to_string()), "the draft names the copy: {}", started.draft);
    // The copy's folder is the original's name and more (`demo-copy`): what is looked for is the original's path where the copy's is not.
    let apart = started.draft.replace(&started.dir.display().to_string(), "");
    assert!(!apart.contains(&original.display().to_string()), "and not the original: {}", started.draft);
    assert!(started.draft.ends_with(' '), "it waits for the person's own words: {:?}", started.draft);
    assert_eq!(snapshot(&original), before, "the original is as it was");
}

#[test]
fn each_change_is_a_copy_of_its_own() {
    let home = home("start-twice");
    let original = plugin(&home.places.plugins_dir, "demo", Kind::Scenes, &[("dawn", "img/dawn.png")]);
    let first = change(&home.places, &original, "demo", "Demo", "glyphs").expect("the first");
    let second = change(&home.places, &original, "demo", "Demo", "glyphs").expect("the second");
    assert_eq!((first.id.as_str(), second.id.as_str()), ("demo-copy", "demo-copy-2"));
    assert_ne!(first.dir, second.dir);
    let notes: Vec<String> = record::all(&home.places.data_dir).into_iter().map(|note| note.copy).collect();
    assert_eq!(notes, ["demo-copy", "demo-copy-2"]);
}

#[test]
fn a_copy_whose_note_cannot_be_kept_is_taken_away_again_and_the_original_is_left_alone() {
    let home = home("start-no-note");
    let original = plugin(&home.places.plugins_dir, "demo", Kind::Scenes, &[("dawn", "img/dawn.png")]);
    let before = snapshot(&original);
    // A file stands where the folder of the notes would be, so no note can be written.
    fs::write(record::folder(&home.places.data_dir), "in the way").expect("a file in the way");

    let why = change(&home.places, &original, "demo", "Demo", "off").unwrap_err();
    assert!(!why.is_empty());
    assert!(!home.places.plugins_dir.join("demo-copy").exists(), "no copy that nothing remembers is left");
    let left: Vec<String> = fs::read_dir(&home.places.plugins_dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(left, ["demo"], "nothing but the original: {left:?}");
    assert_eq!(snapshot(&original), before);
}

#[test]
fn a_new_look_is_the_template_under_the_first_name_that_is_free() {
    let home = home("start-look");
    let first = new_look(&home.places).expect("a new look");
    assert_eq!((first.id.as_str(), first.name.as_str()), ("my-look", "My Look"));
    for file in ["plugin.toml", "init.luau", "README.md", "img/sky.png"] {
        assert!(first.dir.join(file).is_file(), "{file}");
    }
    assert!(first.draft.contains(&first.dir.display().to_string()) && first.draft.contains("cursio plugin check"), "{}", first.draft);
    assert!(first.draft.ends_with(' '));
    assert!(record::all(&home.places.data_dir).is_empty(), "a look that is new has no original to go back to");

    let second = new_look(&home.places).expect("another");
    assert_eq!(second.id, "my-look-2");
    // A name that something stands under, whatever the case of it, is not taken again.
    fs::create_dir(home.places.plugins_dir.join("My-Look-3")).expect("a folder");
    assert_eq!(new_look(&home.places).expect("the next").id, "my-look-4");
}
