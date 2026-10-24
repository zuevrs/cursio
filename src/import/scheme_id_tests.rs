//! The id of a look that came from another terminal tells two palettes apart also when their names have no ASCII letter in them (b158:
//! `scheme_id` let only ASCII letters and digits into the id, so every Russian, Japanese or emoji name of one terminal was
//! `imported-terminal-colours`, the second import of such a palette wrote over the first one's file, and the undo of the second took
//! that file away and could not bring the first back).

use super::*;
use crate::testkit::hostile;
use std::collections::HashSet;

/// A name, and the id it has: the first eight hexadecimal digits of the SHA-256 of the name's bytes at its end, as `hashlib` of Python
/// gives them (said again here so that a change of the hash cannot move ids that people have already).
const IDS: [(&str, &str); 6] = [
    ("Тёмная", "imported-terminal-colours-1eecfcaa"),
    ("Светлая", "imported-terminal-colours-f0cd3a60"),
    ("ダーク", "imported-terminal-colours-33935e9c"),
    ("\u{1f600}", "imported-terminal-colours-f0443a34"),
    // What of the name is ASCII stays in the id, and the hash tells it from the same word with nothing else.
    ("Nord Ночь", "imported-terminal-nord-58843fee"),
    ("Ünïcödé", "imported-terminal-n-c-d-39af95d0"),
];

#[test]
fn a_name_with_a_letter_outside_ascii_ends_its_id_with_a_hash_of_the_name() {
    for (name, id) in IDS {
        assert_eq!(scheme_id(Source::Terminal, Some(name)), id, "{name}");
        assert!(valid_id(id), "{id}");
    }
    let ids: HashSet<&str> = IDS.iter().map(|(_, id)| *id).collect();
    assert_eq!(ids.len(), IDS.len(), "no two of these names share an id");
}

/// A name that is ASCII is told as it always was: the ids that people have are not moved, and nothing is added to them.
#[test]
fn a_name_that_is_ascii_gives_the_id_it_always_gave() {
    let long = "a".repeat(500);
    let cases: [(Source, Option<&str>, String); 8] = [
        (Source::Iterm, Some("Solarized Dark!"), "imported-iterm-solarized-dark".into()),
        (Source::Ghostty, Some("nord"), "imported-ghostty-nord".into()),
        (Source::Alacritty, None, "imported-alacritty-colours".into()),
        (Source::Terminal, Some(""), "imported-terminal-colours".into()),
        (Source::Terminal, Some("   "), "imported-terminal-colours".into()),
        (Source::Terminal, Some("../../etc/passwd"), "imported-terminal-etc-passwd".into()),
        (Source::WezTerm, Some(long.as_str()), format!("imported-wezterm-{}", "a".repeat(32))),
        (Source::Terminal, Some("Pro"), "imported-terminal-pro".into()),
    ];
    for (source, name, id) in cases {
        assert_eq!(scheme_id(source, name), id, "{name:?}");
    }
}

/// The longest id there can be: the longest word of a terminal, 32 letters of the name, and the hash. `valid_id` holds at most 64 bytes.
#[test]
fn the_longest_id_is_still_an_id() {
    let name = format!("{}\u{416}", "a".repeat(100));
    let id = scheme_id(Source::Alacritty, Some(&name));
    assert_eq!(id, format!("imported-alacritty-{}-{}", "a".repeat(32), &crate::sha256::hex(name.as_bytes())[..8]));
    assert_eq!(id.len(), 60);
    assert!(valid_id(&id), "{id}");
    // No terminal has a longer word than that one.
    assert!(Source::ALL.iter().all(|source| source.word().len() <= "alacritty".len()));
}

#[test]
fn every_hostile_name_is_an_id_and_the_ones_that_are_not_ascii_are_each_their_own() {
    for source in Source::ALL {
        let mut own = HashSet::new();
        let mut not_ascii = 0;
        for (what, text) in hostile::texts() {
            let id = scheme_id(source, Some(&text));
            assert!(valid_id(&id), "{what} of {source:?}: {id}");
            if !text.is_ascii() {
                not_ascii += 1;
                assert!(own.insert(id.clone()), "{what} of {source:?}: {id} is the id of another name");
            }
        }
        assert!(not_ascii > 10, "the corpus has names that are not ASCII");
    }
}

fn palette_named(name: &str, bg: [u8; 3]) -> Imported {
    let mut imported = Imported::new(Source::Terminal);
    imported.palette_name = Some(name.into());
    imported.set_colours(Colours { fg: Some([0xd8, 0xde, 0xe9]), bg: Some(bg), ..Colours::default() });
    imported.finish()
}

/// What happened to a person with two profiles of Terminal.app that are named in Russian.
#[test]
fn two_palettes_of_one_terminal_with_names_in_russian_are_two_files_and_the_undo_of_the_second_leaves_the_first() {
    let dir = tests_folder("scheme-id-two");
    let (config, data, schemes) = (dir.join("config.toml"), dir.join("data"), dir.join("schemes"));
    let dark = ("Тёмная", [0x10, 0x12, 0x18]);
    let light = ("Светлая", [0xf5, 0xf0, 0xe6]);
    let first = apply_in(&config, &data, &palette_named(dark.0, dark.1), 1_791_900_000).unwrap();
    let second = apply_in(&config, &data, &palette_named(light.0, light.1), 1_791_900_100).unwrap();
    assert_ne!(first.scheme_id, second.scheme_id);
    assert_ne!(first.scheme_file, second.scheme_file, "the second look has a file of its own");
    let (found, broken) = read_schemes(&schemes);
    assert!(broken.is_empty(), "{broken:?}");
    let mut looks: Vec<(String, [u8; 3])> = found.iter().map(|file| (file.name.clone(), file.bg)).collect();
    looks.sort();
    assert_eq!(
        looks,
        [(format!("Imported: Terminal.app {}", light.0), light.1), (format!("Imported: Terminal.app {}", dark.0), dark.1)],
        "both looks are there, each with its own colours"
    );
    // The second import taken back takes its look away and leaves the first, which the config is put back to.
    undo_in(&data, 1_791_900_200).unwrap();
    let (left, _) = read_schemes(&schemes);
    assert_eq!(left.iter().map(|file| file.name.clone()).collect::<Vec<_>>(), [format!("Imported: Terminal.app {}", dark.0)]);
    let text = std::fs::read_to_string(&config).unwrap();
    assert!(text.contains(&format!("theme = \"{}\"", first.scheme_id.as_deref().unwrap())), "{text}");
    // The same palette imported again is the same file: a look is brought up to date and not copied.
    let again = apply_in(&config, &data, &palette_named(dark.0, dark.1), 1_791_900_300).unwrap();
    assert_eq!(again.scheme_file, first.scheme_file);
    assert_eq!(read_schemes(&schemes).0.len(), 1);
}
