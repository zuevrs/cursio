//! What is typed after the last separator narrows the names of a folder whichever way the keyboard and the disk write a letter: `й` is one character from the keyboard, and a name that came out
//! of a zip or off an older disk has it as `и` and a breve. A name the disk has in one spelling is found by the other, and a letter without its mark is another letter.
use super::browse::*;
use std::io;
use unicode_segmentation::UnicodeSegmentation;

fn child(name: &str, is_dir: bool) -> Child {
    Child { name: name.to_string(), is_dir }
}

/// One name written whole and written in parts: a Russian letter with a breve, one with a diaeresis, and an accent.
const PAIRS: [(&str, &str); 3] = [
    ("\u{419}\u{43e}\u{433}\u{430}", "\u{418}\u{306}\u{43e}\u{433}\u{430}"),
    ("\u{41e}\u{442}\u{447}\u{451}\u{442}", "\u{41e}\u{442}\u{447}\u{435}\u{308}\u{442}"),
    ("Caf\u{e9}", "Cafe\u{301}"),
];

/// The names of a folder that has `on_disk` and one that is nothing like it, narrowed by `leaf` as a person typed it.
fn narrowed_names(on_disk: &str, leaf: &str) -> Vec<String> {
    let all = vec![child(on_disk, true), child("zzz", true)];
    let look = look_with(false, &format!("/work/{leaf}"), None, &|_| Ok::<_, io::Error>(all.clone())).expect("a look");
    look.rows.map(|rows| rows.into_iter().map(|row| row.name).collect()).unwrap_or_default()
}

#[test]
fn what_is_typed_narrows_the_names_whichever_way_the_keyboard_and_the_disk_write_a_letter() {
    for (whole, parts) in PAIRS {
        assert_ne!(whole, parts, "the pair is two spellings");
        for (on_disk, typed) in [(whole, parts), (parts, whole), (whole, whole), (parts, parts)] {
            let first_letter = typed.graphemes(true).next().expect("a letter").to_string();
            for leaf in [typed.to_string(), first_letter, typed.to_lowercase()] {
                assert_eq!(narrowed_names(on_disk, &leaf), [on_disk], "{leaf:?} is typed, and {on_disk:?} is on the disk");
            }
        }
    }
}

#[test]
fn a_letter_without_its_mark_is_another_letter_and_names_the_other_name() {
    let (whole, parts) = PAIRS[0];
    for on_disk in [whole, parts] {
        assert!(narrowed_names(on_disk, "\u{438}").is_empty(), "`и` does not begin {on_disk:?}");
        assert!(narrowed_names(on_disk, "\u{438}\u{43e}").is_empty());
    }
}

/// The two spellings of a letter that every place that looks for a person's words is held against (`testkit::text_folding_pairs::SPELLINGS`): what is typed narrows a folder whose name has the
/// letter in either of them, and a mark typed alone is no letter that is found.
#[test]
fn the_names_of_a_folder_are_narrowed_by_the_two_spellings_of_a_letter_for_one() {
    use crate::testkit::text_folding_pairs::{self as pairs, Outcome};
    pairs::spellings("project picker", |pair| {
        if narrowed_names(pair.text, pair.query).iter().any(|name| name == pair.text) { Outcome::found(Vec::new()) } else { Outcome::not_found() }
    });
}
