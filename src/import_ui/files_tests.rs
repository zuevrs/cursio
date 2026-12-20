//! What the dialog looks at before a try and after one that failed, to know whether the window that is open has to read its files again (`files`): the bytes of the settings file and of each
//! look, and nothing else. Every file is in a folder of the test's own.

use super::files::Files;
use std::path::Path;

/// The settings file and the looks of the folder as they are now.
fn seen(folder: &Path) -> Files {
    Files::of(&folder.join("config.toml"), &folder.join("schemes"))
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("a folder to write in")).expect("the folder");
    std::fs::write(path, text).expect("a file");
}

#[test]
fn no_settings_file_and_no_folder_of_looks_are_the_same_as_a_settings_file_that_cannot_be_read() {
    let folder = crate::testkit::import::tests_folder("files-nothing");
    let nothing = seen(&folder);
    assert_eq!(nothing, seen(&folder), "the same disk is seen as the same");
    // A folder where the settings file would be holds no text to read, and is as good as no file.
    std::fs::create_dir(folder.join("config.toml")).expect("a folder");
    assert_eq!(seen(&folder), nothing);
}

#[test]
fn a_settings_file_that_is_written_changed_or_taken_away_is_a_change() {
    let folder = crate::testkit::import::tests_folder("files-config");
    let config = folder.join("config.toml");
    let nothing = seen(&folder);

    write(&config, "theme = \"dark\"\n");
    let dark = seen(&folder);
    assert_ne!(dark, nothing, "a settings file that was made");
    write(&config, "theme = \"dark\"\n");
    assert_eq!(seen(&folder), dark, "the same bytes are the same file, whenever they were written");
    write(&config, "theme = \"light\"\n");
    assert_ne!(seen(&folder), dark, "a setting that was put back");
    std::fs::remove_file(&config).expect("the file goes");
    assert_eq!(seen(&folder), nothing, "a settings file that was taken away");
}

#[test]
fn a_look_that_is_written_changed_or_taken_away_is_a_change_and_what_is_not_a_look_is_not() {
    let folder = crate::testkit::import::tests_folder("files-looks");
    let night = folder.join("schemes").join("imported-wt-night.toml");
    let nothing = seen(&folder);

    write(&night, "background = \"#2e3440\"\n");
    let nord = seen(&folder);
    assert_ne!(nord, nothing, "a look that came");
    write(&night, "background = \"#3b4252\"\n");
    let other = seen(&folder);
    assert_ne!(other, nord, "colours that were put back over a look of the same name");
    write(&night, "background = \"#2e3440\"\n");
    assert_eq!(seen(&folder), nord);

    // A note of a person's, a new file that a writer has not put in its place yet and a folder that is named as a look are not what the window dresses itself from.
    let looks = folder.join("schemes");
    write(&looks.join("notes.txt"), "kept by a person\n");
    write(&looks.join("imported-wt-night.toml.partial"), "backgr");
    std::fs::create_dir(looks.join("folder.toml")).expect("a folder");
    assert_eq!(seen(&folder), nord);

    std::fs::remove_file(&night).expect("the look goes");
    assert_eq!(seen(&folder), nothing, "a look that was taken away");
}
