//! The names that Windows keeps for a device, as the one table that every place which makes a file or a folder from a word asks (`names_a_device`). Strings alone: nothing is made on a disk, and the
//! answers are the same wherever the tests run, for the places that ask the table ask `cfg!(windows)` of themselves before they act on it.

use super::names_a_device;

/// Names that Windows keeps for a device, each in a way that it is one: the four of old (`CON`, `PRN`, `AUX`, `NUL`), the ports `COM0` to `COM9` and `LPT0` to `LPT9`, the console's two names with their
/// dollar signs, the ports with a superscript one, two or three; each in any case, with an ending after a dot, and with blanks between the name and the dot of its ending.
const DEVICES: &[&str] = &[
    "CON",
    "con",
    "Prn",
    "aux",
    "NUL",
    "nul.txt",
    "Nul.tar.gz",
    "COM0",
    "com1",
    "COM9.log",
    "lpt0",
    "LPT1",
    "lpt9.x",
    "CONIN$",
    "conin$",
    "ConOut$",
    "CONOUT$.txt",
    "conout$.tar.gz",
    "COM\u{b9}",
    "com\u{b2}",
    "Com\u{b3}.txt",
    "LPT\u{b9}",
    "lpt\u{b2}.x",
    "LPT\u{b3}",
    "nul .txt",
    "COM1  .log",
    "CONOUT$ .txt",
    "lpt\u{b9} .x",
    "con..txt",
    "aux.",
    "NUL .",
];

/// Names that only look like one: a name that goes on or begins differently, a number that is not a port, the console's name without its dollar sign or with more of them, a digit that is not the first three
/// superscripts, and a blank inside the name.
const NAMES: &[&str] = &[
    "",
    "console",
    "nullable",
    "aux1",
    "my.nul",
    ".nul",
    "x.con.txt",
    "prnt",
    "unul",
    "nul_",
    "com",
    "lpt",
    "COM10",
    "LPT10",
    "COM00",
    "CONIN",
    "CONOUT",
    "conin.txt",
    "my.conin$",
    "xCONOUT$",
    "CONOUT$x",
    "CONIN$$",
    "$CONIN$",
    "COM\u{b9}\u{b9}",
    "COM\u{b9}0",
    "LPT\u{2074}",
    "COM\u{bd}",
    "nul x.txt",
    "notes.md",
];

#[test]
fn every_name_that_windows_keeps_for_a_device_is_one_in_any_case_and_with_any_ending() {
    for name in DEVICES {
        assert!(names_a_device(name), "{name:?}");
    }
}

#[test]
fn a_name_that_only_looks_like_a_device_is_a_name() {
    for name in NAMES {
        assert!(!names_a_device(name), "{name:?}");
    }
}

#[test]
fn a_path_is_asked_one_part_at_a_time_and_a_part_is_a_device_wherever_it_stands() {
    // The callers ask each part of a path, and never the path: the parts that are devices are the same whatever stands before and after them.
    let paths: [(&str, &[&str]); 6] = [
        ("a/nul/b.txt", &["nul"]),
        (r"C:\work\CONOUT$\log", &["CONOUT$"]),
        ("src/COM\u{b9}.d/COM2", &["COM\u{b9}.d", "COM2"]),
        ("docs/console/notes.md", &[]),
        ("./con/../prn.txt", &["con", "prn.txt"]),
        ("plugins/conin/CONIN$", &["CONIN$"]),
    ];
    for (path, devices) in paths {
        let found: Vec<&str> = path.split(['/', '\\']).filter(|part| names_a_device(part)).collect();
        assert_eq!(found, devices, "{path}");
        assert!(!names_a_device(path), "{path}: a path is no name of a device, whatever its parts are");
    }
}
