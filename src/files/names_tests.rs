//! The words that say why a name cannot be used on Windows: one table of what it keeps from a name, read the same wherever the tests run, and nothing said where a name is a name.

use super::names::{why_not, why_not_on};

const COLON: &str = "a name cannot hold a colon here";
const AT_THE_END: &str = "a name cannot end with a dot or a blank here";

#[test]
fn windows_says_in_one_sentence_why_a_name_cannot_be_used() {
    let table: &[(&str, Option<&str>)] = &[
        ("notes: v2.md", Some(COLON)),
        ("C:file", Some(COLON)),
        ("a<b", Some("a name cannot hold a less-than sign here")),
        ("a>b", Some("a name cannot hold a greater-than sign here")),
        ("say \"hi\"", Some("a name cannot hold a double quote here")),
        ("a|b", Some("a name cannot hold a bar here")),
        ("what?", Some("a name cannot hold a question mark here")),
        ("*.md", Some("a name cannot hold a star here")),
        // The first of the characters that it finds is the one it says.
        ("a?b:c", Some("a name cannot hold a question mark here")),
        // A name that belongs to a device: in any case, with or without an ending.
        ("NUL", Some("NUL is a name that Windows keeps for a device")),
        ("nul", Some("NUL is a name that Windows keeps for a device")),
        ("Nul.txt", Some("NUL is a name that Windows keeps for a device")),
        ("nul.tar.gz", Some("NUL is a name that Windows keeps for a device")),
        ("con", Some("CON is a name that Windows keeps for a device")),
        ("PRN.md", Some("PRN is a name that Windows keeps for a device")),
        ("aux", Some("AUX is a name that Windows keeps for a device")),
        ("COM1", Some("COM1 is a name that Windows keeps for a device")),
        ("com9.log", Some("COM9 is a name that Windows keeps for a device")),
        ("LPT1", Some("LPT1 is a name that Windows keeps for a device")),
        ("lpt9.x", Some("LPT9 is a name that Windows keeps for a device")),
        // A dot or a blank at the end is dropped.
        ("report.", Some(AT_THE_END)),
        ("docs ", Some(AT_THE_END)),
        ("...", Some(AT_THE_END)),
        // What is a name there: near misses of a device, and what a name usually is.
        ("COM0", None),
        ("COM10", None),
        ("LPT0", None),
        ("com", None),
        ("CONSOLE", None),
        ("nullable", None),
        ("aux2", None),
        ("my.nul", None),
        (".gitignore", None),
        ("notes.md", None),
        ("a.b.c", None),
        ("spaced name.md", None),
        ("\u{41e}\u{442}\u{447}\u{435}\u{442} \u{2116}1.md", None),
        ("", None),
    ];
    for (part, says) in table {
        assert_eq!(why_not_on(true, part).as_deref(), *says, "{part:?}");
    }
}

#[test]
fn a_mac_or_a_linux_says_nothing_of_any_name() {
    for part in ["notes: v2.md", "a<b", "a|b", "what?", "*", "NUL", "nul.txt", "COM1", "lpt9", "report.", "docs ", "..."] {
        assert_eq!(why_not_on(false, part), None, "{part:?}");
        // And the one that asks this computer says what the one that is told which computer it is says of it.
        assert_eq!(why_not(part), why_not_on(cfg!(windows), part), "{part:?}");
    }
}

#[test]
fn what_it_says_follows_a_colon_and_has_no_full_stop_or_colon_of_its_own() {
    for part in ["a:b", "a<b", "a>b", "a\"b", "a|b", "a?b", "a*b", "NUL", "COM3", "end.", "end "] {
        let says = why_not_on(true, part).expect(part);
        assert!(!says.ends_with('.') && !says.contains(':'), "{part:?}: {says}");
    }
}
