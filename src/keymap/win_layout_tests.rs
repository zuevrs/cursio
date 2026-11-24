//! The layouts of Windows as a model (k3 of `build205_win_native_keys`): what a press of a key arrives as (`Layout::delivered`, which is GPUI's rule once the cells are the ones
//! of that system) and the chords that are bound beside a chord of the table so that the key a person means works (`Layout::twins_of`), on the layouts of
//! `win_layout_fixtures_tests`, which were read from the system. The keymap's own test of the same is `app/win_layout_keys_tests.rs`.
//!
//! What these pin, with the Russian layout first as it is the first test of every item:
//!
//! - a LETTER key arrives as its Latin letter on every layout (`с` is `c`: `MapVirtualKeyW(vk, MAPVK_VK_TO_CHAR)` names a letter's virtual key), so Ctrl+С, Ctrl+В, Ctrl+Ф and
//!   Ctrl+Я are `ctrl-c`, `ctrl-d`, `ctrl-a` and `ctrl-z` already and need no fallback;
//! - a SIGN or a digit key arrives as what it types: the key where `[` is on a US keyboard is `х` on a Russian one, so `ctrl-[` has no key there, and Shift is spent on the
//!   sign (`ctrl-shift-]` is `ctrl-}` on a US keyboard and `ctrl-Ъ` on a Russian one), so a chord of the table with Shift and a sign has no key on ANY layout until a twin is bound.

use super::chord::{Chord, Mods};
use super::layout::{Layout, POSITIONS, SCAN_CODES};
use super::layout_fixtures_tests::nine;
use super::win_layout_fixtures_tests::{RUSSIAN, US, layouts};
use super::windows::{ENTRIES, Plan};
use std::collections::BTreeSet;

fn layout(who: &str) -> Layout {
    layouts().into_iter().find(|(name, _, _)| *name == who).unwrap_or_else(|| panic!("no layout {who}")).2
}

fn chord(text: &str) -> Chord {
    Chord::parse(text).unwrap_or_else(|| panic!("{text} is not a chord"))
}

fn held(words: &str) -> Mods {
    words.split('-').fold(Mods::NONE, |mods, word| match word {
        "ctrl" => Mods { ctrl: true, ..mods },
        "alt" => Mods { alt: true, ..mods },
        "shift" => Mods { shift: true, ..mods },
        other => panic!("{other} is not a modifier"),
    })
}

fn place(legend: &str) -> usize {
    POSITIONS.iter().position(|(_, one)| *one == legend).unwrap_or_else(|| panic!("no key {legend}"))
}

/// What a press of the key at the place of `legend` on a US keyboard, holding `words`, arrives as on `who`.
fn arrives(who: &str, legend: &str, words: &str) -> String {
    layout(who).delivered(place(legend), held(words)).unparse()
}

/// The twins of a chord on a layout, in the order they are bound.
fn twins(who: &str, text: &str) -> Vec<String> {
    layout(who).twins_of(&chord(text)).iter().map(Chord::unparse).collect()
}

#[test]
fn the_scan_codes_are_the_keys_of_positions_and_a_us_keyboard_types_each_legend_where_it_is() {
    assert_eq!(SCAN_CODES.len(), POSITIONS.len());
    let mut once = SCAN_CODES.to_vec();
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), SCAN_CODES.len(), "no key twice");
    for (row, (_, legend)) in US.iter().zip(POSITIONS) {
        assert_eq!(row.0, legend);
        if legend != "iso" {
            assert_eq!(row.1[0], legend, "the key at the place of `{legend}` types it on a US keyboard");
        }
    }
}

#[test]
fn ctrl_and_a_russian_letter_is_the_chord_of_the_latin_letter_on_the_same_key() {
    // The ЙЦУКЕН letters with the Latin letter of the key they are on.
    const LETTERS: [(&str, &str); 26] = [
        ("й", "q"), ("ц", "w"), ("у", "e"), ("к", "r"), ("е", "t"), ("н", "y"), ("г", "u"), ("ш", "i"), ("щ", "o"), ("з", "p"), ("ф", "a"), ("ы", "s"), ("в", "d"),
        ("а", "f"), ("п", "g"), ("р", "h"), ("о", "j"), ("л", "k"), ("д", "l"), ("я", "z"), ("ч", "x"), ("с", "c"), ("м", "v"), ("и", "b"), ("т", "n"), ("ь", "m"),
    ];
    let russian = layout("Russian");
    for (cyrillic, latin) in LETTERS {
        // The key is the one that types the capital with Shift: the letter on its cap.
        let (legend, _) = RUSSIAN.iter().find(|(_, cells)| cells[1].to_lowercase() == cyrillic).unwrap_or_else(|| panic!("no key types {cyrillic}"));
        assert_eq!(*legend, latin, "{cyrillic} is on the key of {latin}");
        for words in ["ctrl", "alt", "ctrl-shift", "alt-shift", "ctrl-alt"] {
            assert_eq!(russian.delivered(place(legend), held(words)), Chord::new(held(words), latin), "{words} and {cyrillic}");
        }
    }
}

#[test]
fn a_letter_has_a_key_on_every_layout_and_a_letter_key_is_the_letter_of_its_virtual_key() {
    let all: BTreeSet<String> = ('a'..='z').map(String::from).collect();
    for (who, _, layout) in layouts() {
        let reached: BTreeSet<String> = (0..POSITIONS.len()).map(|position| layout.delivered(position, held("ctrl")).key).filter(|key| all.contains(key)).collect();
        assert_eq!(reached, all, "{who}: every letter is a key");
    }
    // Where the letters are as on a US keyboard, so is every key of them, whatever else the layout types.
    for who in ["US", "Russian", "Ukrainian", "Greek", "Hebrew", "Polish"] {
        let layout = layout(who);
        for (position, (_, legend)) in POSITIONS.iter().enumerate().filter(|(_, (_, legend))| legend.len() == 1 && legend.as_bytes()[0].is_ascii_lowercase()) {
            assert_eq!(layout.delivered(position, held("ctrl")).key, *legend, "{who}: the key of {legend}");
        }
    }
}

#[test]
fn the_keys_that_sit_where_the_signs_sit_arrive_as_what_they_type_and_shift_is_spent_on_them() {
    // `(legend of the key on a US keyboard, what Ctrl and the key arrive as, with Shift too)`: the `ё`, `х`, `ъ`, `ж`, `э`, `б` and `ю` of a Russian keyboard, and the key of `/`,
    // which types a full stop there.
    for (legend, plain, shifted) in [("`", "ё", "Ё"), ("[", "х", "Х"), ("]", "ъ", "Ъ"), (";", "ж", "Ж"), ("'", "э", "Э"), (",", "б", "Б"), (".", "ю", "Ю"), ("/", ".", ",")] {
        assert_eq!(arrives("Russian", legend, "ctrl"), format!("ctrl-{plain}"), "the key of {legend}");
        assert_eq!(arrives("Russian", legend, "ctrl-shift"), format!("ctrl-{shifted}"), "the key of {legend} with Shift");
    }
    for (legend, plain, shifted) in [("[", "[", "{"), ("]", "]", "}"), (",", ",", "<"), (".", ".", ">"), ("\\", "\\", "|"), ("=", "=", "+"), ("-", "-", "_"), ("0", "0", ")")] {
        assert_eq!(arrives("US", legend, "ctrl"), format!("ctrl-{plain}"));
        assert_eq!(arrives("US", legend, "ctrl-shift"), format!("ctrl-{shifted}"), "no press arrives as `ctrl-shift-{legend}`");
    }
    // A letter keeps its Shift.
    assert_eq!(arrives("Russian", "c", "ctrl-shift"), "ctrl-shift-c");
    assert_eq!(arrives("US", "t", "ctrl-shift"), "ctrl-shift-t");
}

/// `(chord of the table or of a person's file, the twins it has on the layout, in the order they are bound)`.
type Cases = &'static [(&'static str, &'static [&'static str])];

/// The chords of the table that have Shift and a sign, on a US layout: `ctrl-}` for `ctrl-shift-]`. The others (a sign or a digit with Control alone) are keys as written.
const US_TWINS: Cases = &[
    ("ctrl-shift-]", &["ctrl-}"]),
    ("ctrl-shift-[", &["ctrl-{"]),
    ("ctrl-shift-,", &["ctrl-<"]),
    ("ctrl-shift-.", &["ctrl->"]),
    ("ctrl-shift-\\", &["ctrl-|"]),
    ("alt-shift-]", &["alt-}"]),
    ("alt-shift-[", &["alt-{"]),
    ("alt-shift-=", &["alt-+"]),
    ("alt-shift-+", &["alt-+"]),
    ("alt-shift--", &["alt-_"]),
    ("alt-shift-0", &["alt-)"]),
    ("ctrl-,", &[]),
    ("ctrl-;", &[]),
    ("ctrl-=", &[]),
    ("ctrl-+", &[]),
    ("ctrl--", &[]),
    ("ctrl-0", &[]),
    ("ctrl-1", &[]),
    ("ctrl-9", &[]),
];

/// Russian: the key where the sign is on a US keyboard, which types a letter of its own; the keys of the digits and of `=`, `-` are the same.
const RUSSIAN_TWINS: Cases = &[
    ("ctrl-shift-]", &["ctrl-Ъ"]),
    ("ctrl-shift-[", &["ctrl-Х"]),
    ("ctrl-shift-,", &["ctrl-Б"]),
    // The key that types a full stop types a comma with Shift: that press is `ctrl-,`, which Settings has (a twin is never bound over a chord that another command has).
    ("ctrl-shift-.", &["ctrl-,", "ctrl-Ю"]),
    ("ctrl-shift-\\", &["ctrl-/"]),
    ("alt-shift-]", &["alt-Ъ"]),
    ("alt-shift-[", &["alt-Х"]),
    ("alt-shift-=", &["alt-+"]),
    ("alt-shift-+", &["alt-+"]),
    ("alt-shift--", &["alt-_"]),
    ("alt-shift-0", &["alt-)"]),
    ("ctrl-,", &["ctrl-б"]),
    ("ctrl-;", &["ctrl-ж"]),
    ("ctrl-[", &["ctrl-х"]),
    ("ctrl-]", &["ctrl-ъ"]),
    ("ctrl-'", &["ctrl-э"]),
    ("ctrl-.", &["ctrl-ю"]),
    ("ctrl-/", &["ctrl-."]),
    ("ctrl-`", &["ctrl-ё"]),
    ("ctrl-=", &[]),
    ("ctrl-+", &[]),
    ("ctrl--", &[]),
    ("ctrl-0", &[]),
    ("ctrl-1", &[]),
    ("ctrl-9", &[]),
];

/// Ukrainian: the same keys, with `ї` and `є`.
const UKRAINIAN_TWINS: Cases = &[("ctrl-shift-]", &["ctrl-Ї"]), ("ctrl-shift-[", &["ctrl-Х"]), ("ctrl-'", &["ctrl-є"]), ("ctrl-;", &["ctrl-ж"]), ("ctrl-,", &["ctrl-б"]), ("ctrl-.", &["ctrl-ю"])];

/// German: the signs are on other keys and with AltGr (which is Control and Alt, and never a chord of the table), so the key at the place of a sign is the one to press.
const GERMAN_TWINS: Cases = &[
    ("ctrl-shift-]", &["ctrl-*"]),
    ("ctrl-shift-[", &["ctrl-Ü"]),
    // On a German keyboard a comma with Shift is a semicolon: `ctrl-shift-,` is `ctrl-;`, which Ask on the side has (the keymap says so, `app/win_layout_keys_tests.rs`).
    ("ctrl-shift-,", &["ctrl-;"]),
    ("ctrl-shift-.", &["ctrl-:"]),
    ("ctrl-shift-\\", &["ctrl-'"]),
    ("ctrl-;", &["ctrl-ö"]),
    ("ctrl-=", &["ctrl-´"]),
    ("ctrl-+", &["ctrl-`"]),
    ("ctrl--", &["ctrl-ß"]),
    ("ctrl-,", &[]),
    ("ctrl-1", &[]),
];

/// French: the digits are typed with Shift, so the key of each digit with Control alone is the sign on it.
const FRENCH_TWINS: Cases = &[
    ("ctrl-1", &["ctrl-&"]),
    ("ctrl-2", &["ctrl-é"]),
    ("ctrl-3", &["ctrl-\""]),
    ("ctrl-4", &["ctrl-'"]),
    ("ctrl-5", &["ctrl-("]),
    ("ctrl-6", &["ctrl--"]),
    ("ctrl-7", &["ctrl-è"]),
    ("ctrl-8", &["ctrl-_"]),
    ("ctrl-9", &["ctrl-ç"]),
    ("ctrl-0", &["ctrl-à"]),
    ("ctrl-shift-]", &["ctrl-£"]),
    ("ctrl-shift-[", &["ctrl-¨"]),
    ("ctrl-shift-,", &["ctrl-?", "ctrl-."]),
    ("ctrl-,", &["ctrl-;"]),
    ("ctrl-;", &[]),
];

/// Dvorak: the key that types a sign is not where it is on a US keyboard. The key that types it comes first, the key at its US place second (and a place that a letter has is none).
const DVORAK_TWINS: Cases = &[
    ("ctrl-shift-]", &["ctrl-}", "ctrl-+"]),
    ("ctrl-shift-,", &["ctrl-<"]),
    ("ctrl-shift-.", &["ctrl->"]),
    ("ctrl-,", &[]),
    ("ctrl-;", &[]),
    ("ctrl-=", &["ctrl-]"]),
];

/// Greek (a dead key where `;` is on a US keyboard) and Hebrew (the brackets the other way round): the first twin of each of the two brackets is the key that is labelled with it.
const GREEK_TWINS: Cases = &[("ctrl-;", &["ctrl-\u{384}"]), ("ctrl-shift-]", &["ctrl-}"]), ("ctrl-,", &[])];
const HEBREW_TWINS: Cases = &[("ctrl-shift-]", &["ctrl-}", "ctrl-{"]), ("ctrl-shift-[", &["ctrl-{", "ctrl-}"])];

#[test]
fn the_twin_of_a_chord_with_a_sign_is_what_the_keys_that_stand_for_it_arrive_as() {
    for (who, cases) in [
        ("US", US_TWINS),
        ("Russian", RUSSIAN_TWINS),
        ("Ukrainian", UKRAINIAN_TWINS),
        ("German", GERMAN_TWINS),
        ("French", FRENCH_TWINS),
        ("Dvorak", DVORAK_TWINS),
        ("Greek", GREEK_TWINS),
        ("Hebrew", HEBREW_TWINS),
    ] {
        for (text, expected) in cases {
            assert_eq!(twins(who, text), expected.to_vec(), "{who}: {text}");
        }
    }
}

#[test]
fn a_letter_a_named_key_text_and_the_windows_key_have_no_twin_on_any_layout() {
    for (who, _, layout) in layouts() {
        for text in [
            "ctrl-c", "ctrl-shift-t", "alt-shift-d", "ctrl-alt-a", "ctrl-tab", "ctrl-shift-tab", "alt-left", "ctrl-alt-shift-left", "ctrl-pagedown", "ctrl-alt-up", "f6", "shift-f10", "menu",
            // Text: a sign with Shift only, or with nothing; and the Windows key, which the system keeps.
            "shift-]", "]", ",", "shift-1", "win-]", "win-shift-]", "win-,",
        ] {
            assert!(layout.twins_of(&chord(text)).is_empty(), "{who}: {text}");
        }
    }
}

#[test]
fn every_chord_of_the_windows_table_with_a_sign_has_a_key_on_every_layout_as_written_or_through_a_twin() {
    let mut chords: Vec<String> = Vec::new();
    for entry in ENTRIES {
        if let Plan::Keys(binds) = &entry.plan {
            for bind in *binds {
                for text in bind.chords {
                    let chord = chord(text);
                    if chord.is_char_key() && !chord.key.chars().all(|c| c.is_ascii_alphabetic()) && (chord.mods.ctrl || chord.mods.alt) && !chords.contains(&chord.unparse()) {
                        chords.push(chord.unparse());
                    }
                }
            }
        }
    }
    // The table has these, with a sign or a digit and Control or Alt: if it gains one, the keys of every layout are looked at again.
    // Mended to the new fact (b3537): `alt-shift-,` of Open diagnostics is the twenty-seventh, and the loop below looks at it on every layout like the rest.
    // Mended to the new fact (b3579 on the stack): the page of keys has `ctrl-shift-/` on Windows as on a Mac, the 28th; the loop below is its look at the keys of every layout.
    assert_eq!(chords.len(), 28, "{chords:?}");
    for (who, _, layout) in layouts() {
        let mut stranded: Vec<&str> = Vec::new();
        for text in &chords {
            let chord = chord(text);
            let twins = layout.twins_of(&chord);
            let mut tries = vec![chord.mods];
            if !chord.mods.shift {
                tries.push(chord.mods.with_shift(true));
            }
            let reached = tries.iter().any(|mods| (0..POSITIONS.len()).any(|position| {
                let arrived = layout.delivered(position, *mods);
                arrived == chord || twins.contains(&arrived)
            }));
            if !reached {
                stranded.push(text);
            }
        }
        assert!(stranded.is_empty(), "{who}: no key makes {stranded:?}");
    }
}

#[test]
fn a_layout_as_the_mac_reads_it_has_the_twin_it_had_and_no_other() {
    for (who, layout) in nine() {
        for text in ["cmd-shift-]", "cmd-[", "cmd-1", "cmd-,", "ctrl-shift-,", "cmd-shift-\\", "cmd-+", "cmd-t", "cmd-shift-t", "cmd-tab"] {
            let chord = chord(text);
            assert_eq!(layout.twins_of(&chord), layout.twin_of(&chord).into_iter().collect::<Vec<_>>(), "{who}: {text}");
        }
    }
}
