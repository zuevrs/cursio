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
        // MENDED to the new fact: `COM0` and `LPT0` stood among the names below (`None`); the system keeps them for a port as it keeps `COM1` and `LPT1`.
        ("COM0", Some("COM0 is a name that Windows keeps for a device")),
        ("LPT0", Some("LPT0 is a name that Windows keeps for a device")),
        // A dot or a blank at the end is dropped.
        ("report.", Some(AT_THE_END)),
        ("docs ", Some(AT_THE_END)),
        ("...", Some(AT_THE_END)),
        // What is a name there: near misses of a device, and what a name usually is.
        ("COM10", None),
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

fn kept_for_a_device(device: &str) -> Option<String> {
    Some(format!("{device} is a name that Windows keeps for a device"))
}

#[test]
fn com0_and_lpt0_are_ports_as_com1_and_lpt1_are() {
    for (part, device) in [("COM0", "COM0"), ("com0", "COM0"), ("Com0.log", "COM0"), ("LPT0", "LPT0"), ("lpt0.x", "LPT0")] {
        assert_eq!(why_not_on(true, part), kept_for_a_device(device), "{part:?}");
    }
}

#[test]
fn the_superscript_digits_of_com_and_lpt_are_ports_too() {
    for (part, device) in [("COM\u{b9}", "COM\u{b9}"), ("com\u{b2}", "COM\u{b2}"), ("Com\u{b3}.txt", "COM\u{b3}"), ("LPT\u{b9}", "LPT\u{b9}"), ("lpt\u{b2}.x", "LPT\u{b2}"), ("LPT\u{b3}", "LPT\u{b3}")] {
        assert_eq!(why_not_on(true, part), kept_for_a_device(device), "{part:?}");
    }
}

#[test]
fn the_two_names_of_the_console_are_devices_in_any_case_and_only_with_their_dollar_sign() {
    for (part, device) in [("CONIN$", "CONIN$"), ("conin$", "CONIN$"), ("CONOUT$", "CONOUT$"), ("Conout$.txt", "CONOUT$")] {
        assert_eq!(why_not_on(true, part), kept_for_a_device(device), "{part:?}");
    }
    for part in ["CONIN", "CONOUT", "conin.txt", "my.conin$"] {
        assert_eq!(why_not_on(true, part), None, "{part:?}");
    }
}

/// `os_fs::names_a_device` is the table that the places which make a file or a folder from a word ask (a fetch among them, where this panel is not), and this is where a person is told why a name is
/// refused: for a name that one calls a device the other does, with the device in capitals.
#[test]
fn the_panel_calls_a_part_a_device_exactly_when_the_table_of_os_fs_does() {
    let parts = [
        "con", "NUL.txt", "COM1", "lpt0", "aux.tar.gz", "CONIN$", "conout$.log", "COM\u{b9}", "lpt\u{b3}.x", "nul .txt", "COM1  .log", "CONOUT$ .txt", "COM10", "CONIN", "CONOUT", "my.nul", "nullable", "COM\u{b9}\u{b9}",
        "LPT\u{2074}", "notes.md", "",
    ];
    for part in parts {
        let says_device = why_not_on(true, part).is_some_and(|words| words.ends_with("is a name that Windows keeps for a device"));
        assert_eq!(says_device, crate::os_fs::names_a_device(part), "{part:?}");
    }
}

#[test]
fn a_mac_or_a_linux_says_nothing_of_any_name() {
    for part in ["notes: v2.md", "a<b", "a|b", "what?", "*", "NUL", "nul.txt", "COM1", "lpt9", "COM0", "com\u{b9}", "CONIN$", "report.", "docs ", "..."] {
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
