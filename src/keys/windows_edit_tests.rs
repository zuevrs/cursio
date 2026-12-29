//! The keys that the shells of Windows read as the edit of their line (k5 of `build205_win_native_keys`): what the window writes for them (`encode_event`, the one
//! encoder that every key of a pane goes through), as bytes that the console of Windows reads as the key that was meant. The console itself is read by the test of
//! `os_conpty/keys_tests.rs`, which runs only on Windows and with a console; this one runs everywhere and holds the encoder to the rows that test pins, so that a change of
//! the encoder fails here, where the console is not needed, and a row of the console test cannot drift from what the window writes.

use super::*;

fn written(source: &str) -> Option<String> {
    encode_event(&crate::testkit::keys::parse(source).unwrap(), TermMode::NONE, true, Event::Press).map(|bytes| String::from_utf8(bytes).unwrap())
}

fn hex(text: &str) -> String {
    text.bytes().map(|byte| format!("{byte:02x}")).collect()
}

/// The keys that edit a line in PowerShell (PSReadLine) and in cmd, with the bytes that the window writes for each and what they mean there:
/// Control-Backspace and Control-Delete delete a word, Control with an arrow moves by a word, Shift with an arrow selects, Control-Home and Control-End go to the ends of the line.
const EDITS: [(&str, &str); 14] = [
    ("ctrl-backspace", "\x08"),
    ("alt-backspace", "\x1b\x7f"),
    ("backspace", "\x7f"),
    ("ctrl-delete", "\x1b[3;5~"),
    ("delete", "\x1b[3~"),
    ("ctrl-left", "\x1b[1;5D"),
    ("ctrl-right", "\x1b[1;5C"),
    ("shift-left", "\x1b[1;2D"),
    ("shift-right", "\x1b[1;2C"),
    ("ctrl-shift-left", "\x1b[1;6D"),
    ("ctrl-shift-right", "\x1b[1;6C"),
    ("ctrl-home", "\x1b[1;5H"),
    ("ctrl-end", "\x1b[1;5F"),
    ("shift-tab", "\x1b[Z"),
];

#[test]
fn the_keys_that_edit_a_line_in_powershell_and_cmd_are_written_as_the_console_reads_them() {
    for (source, bytes) in EDITS {
        assert_eq!(written(source).as_deref(), Some(bytes), "{source}");
    }
}

/// Alt and Enter, and F11, are no command's on Windows (no window of ours has a full screen to toggle with them), so a program in the pane is given both as they are: an agent
/// reads Alt-Enter as a new line, and F11 is a function key like the others.
#[test]
fn alt_enter_and_f11_are_typed_to_the_program_as_they_are() {
    assert_eq!(written("alt-enter").as_deref(), Some("\x1b\r"));
    assert_eq!(written("f11").as_deref(), Some("\x1b[23~"));
    assert_eq!(written("shift-f11").as_deref(), Some("\x1b[23;2~"));
    assert_eq!(written("ctrl-f11").as_deref(), Some("\x1b[23;5~"));
}

/// The rows of the console test that name a key (`AS_WRITTEN`, which that test sends to a console as hex and reads back) are the bytes that the encoder writes for the key
/// of that name: the first and the second column of each row are read from the file, so a row cannot say what the encoder does not.
#[test]
fn the_rows_of_the_console_test_that_name_a_key_are_what_the_encoder_writes_for_it() {
    let text = crate::testkit::tree::read("core/src/os_conpty/keys_tests.rs").replace("\r\n", "\n");
    let from = text.find("const AS_WRITTEN").expect("the console test has its table of what the window writes");
    let rows: Vec<(String, String)> = text[from..]
        .lines()
        .skip(1)
        .take_while(|line| line.trim() != "];")
        .filter_map(|line| {
            let mut parts = line.trim().strip_prefix("(\"")?.split("\", \"");
            Some((parts.next()?.to_string(), parts.next()?.to_string()))
        })
        .collect();
    assert!(rows.len() >= 4, "the table of the console test has its rows: {rows:?}");
    let mut keys = 0;
    for (name, bytes) in &rows {
        // A row that is not a key (a report of focus, the brackets of a paste, a key of the win32 input mode) names what it is in words.
        if name.contains(' ') || name.contains(',') {
            continue;
        }
        let keystroke = crate::testkit::keys::parse(name).unwrap_or_else(|_| panic!("{name} is a row of keys that GPUI reads"));
        keys += 1;
        let told = encode_event(&keystroke, TermMode::NONE, true, Event::Press).map(|told| told.iter().map(|byte| format!("{byte:02x}")).collect::<String>());
        assert_eq!(told.as_deref(), Some(bytes.as_str()), "{name}: the console test sends {bytes}");
    }
    assert!(keys >= 4, "the rows that are keys were found: {keys}");
    // The rows of the table above are the ones that the console test sends, in the bytes that are written here.
    for (source, bytes) in EDITS {
        if let Some((_, row)) = rows.iter().find(|(name, _)| name == source) {
            assert_eq!(*row, hex(bytes), "{source}");
        }
    }
}
