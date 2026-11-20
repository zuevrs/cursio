//! A name typed for a new file or folder that Windows keeps from a name (a colon, the name of a device, a `?`, a dot at the end) is refused with the reason in the words that a plan's Save
//! to file says it in (`files::names`). A Mac or a Linux keeps every one of them as it is, and there they are names as any other.

use super::*;

fn root() -> &'static Path {
    if cfg!(windows) { Path::new(r"C:\cursio-no-such-project\app") } else { Path::new("/cursio-no-such-project/app") }
}

#[test]
fn a_name_that_windows_keeps_from_a_name_is_refused_with_the_reason_and_is_a_name_anywhere_else() {
    for (typed, why) in [
        ("notes: v2.md", "a name cannot hold a colon here"),
        ("docs/a:b", "a name cannot hold a colon here"),
        ("src/nul", "NUL is a name that Windows keeps for a device"),
        ("COM1.txt", "COM1 is a name that Windows keeps for a device"),
        // MENDED to the new fact: `COM0` stood in the names that are made as they were (below); the system keeps it for a port as it keeps `COM1` (`files::names::device`).
        ("COM0", "COM0 is a name that Windows keeps for a device"),
        ("what?.md", "a name cannot hold a question mark here"),
        ("report.", "a name cannot end with a dot or a blank here"),
    ] {
        let made = new_path(root(), typed, Make::File);
        if cfg!(windows) {
            assert_eq!(made, Err(format!("The file was not made: {why}")), "{typed:?}");
        } else {
            assert!(made.is_ok(), "{typed:?} is a name here: {made:?}");
        }
    }
}

#[test]
fn a_folder_is_refused_in_the_same_words_with_its_own_word_and_a_device_in_a_folder_on_the_way_too() {
    for (typed, why) in [("aux", "AUX is a name that Windows keeps for a device"), ("lpt1/x.md", "LPT1 is a name that Windows keeps for a device"), ("a|b/", "a name cannot hold a bar here")] {
        let made = new_path(root(), typed, Make::Folder);
        if cfg!(windows) {
            assert_eq!(made, Err(format!("The folder was not made: {why}")), "{typed:?}");
        } else {
            assert!(made.is_ok(), "{typed:?} is a name here: {made:?}");
        }
    }
}

#[test]
fn a_name_that_is_a_name_on_windows_too_is_made_as_it_was() {
    for typed in ["console", "com10.md", "nullable", "aux2.txt", "my.nul", "notes - v2.md"] {
        assert!(new_path(root(), typed, Make::File).is_ok(), "{typed:?}");
    }
}
