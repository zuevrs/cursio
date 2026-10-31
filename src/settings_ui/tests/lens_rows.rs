//! The three switches of the output lenses on the Terminal page without a window: what each writes into `[terminal]`, read back from a file of
//! someone's own and from the template, with what a person wrote beside them left as it was. (The rows as they are drawn are the window tests of
//! `window_tests/lens_rows.rs`.)

use super::*;
use crate::config::LensDoors;
use crate::config_edit::{Change, Setting};

/// What a switch writes when it is turned, and how its key is read back from the file.
type Writes = fn(bool) -> Pick;
type Reads = fn(&LensDoors) -> bool;

/// A file of someone's own: its comments, and the keys it has besides, must be what they were after any change of ours.
const OWN: &str = "# my own settings\ntheme = \"dark\"  # I like it so\n\n[terminal]\n# history\nscrollback = 5000\nlens_long = false # too much\n";

#[test]
fn each_switch_writes_its_key_into_the_terminal_table() {
    assert_eq!(Pick::LensJson(false).changes(), [Change::Set { table: "terminal", key: "lens_json", value: Setting::Bool(false) }]);
    assert_eq!(Pick::LensStacktrace(false).changes(), [Change::Set { table: "terminal", key: "lens_stacktrace", value: Setting::Bool(false) }]);
    assert_eq!(Pick::LensLong(true).changes(), [Change::Set { table: "terminal", key: "lens_long", value: Setting::Bool(true) }]);
}

#[test]
fn each_switch_is_read_back_off_and_on_from_a_file_that_began_as_either_and_the_others_are_as_they_were() {
    let picks: [(&str, Writes, Reads); 3] = [
        ("lens_json", Pick::LensJson, |doors| doors.json),
        ("lens_stacktrace", Pick::LensStacktrace, |doors| doors.stacktrace),
        ("lens_long", Pick::LensLong, |doors| doors.long),
    ];
    for start in [OWN, config::TEMPLATE, ""] {
        for (key, pick, door) in picks {
            let before = LensDoors::of(&Config::parse(start).unwrap().terminal);
            for on in [false, true] {
                let text = crate::config_edit::apply(start, &pick(on).changes()).unwrap();
                let after = LensDoors::of(&Config::parse(&text).unwrap().terminal);
                assert_eq!(door(&after), on, "{key} {on}: {text}");
                for (other, _, other_door) in picks.iter().filter(|(other, _, _)| *other != key) {
                    assert_eq!(other_door(&after), other_door(&before), "{other} is as it was after {key} {on}: {text}");
                }
                assert_eq!(text.lines().filter(|line| line.trim_start().starts_with(&format!("{key} = "))).count(), 1, "the key is in the file once: {text}");
            }
        }
    }
    let text = crate::config_edit::apply(OWN, &Pick::LensJson(false).changes()).unwrap();
    assert!(text.contains("# my own settings") && text.contains("# I like it so") && text.contains("# history") && text.contains("# too much"), "{text}");
}
