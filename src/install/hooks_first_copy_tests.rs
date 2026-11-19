//! The copy that `cursio hooks install` keeps beside an agent's settings is the file as the person had it before Cursio first changed it, and it stays so through the uninstall that follows and the
//! install after that. The hooks are written in Cursio's own layout (two spaces, line feeds, no mark), so the copy is the one place where the person's layout is kept: a copy that the uninstall took
//! of the file with Cursio's hooks in it would be all that was left of it.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::vendors::claude::claude_command_at_for;

/// A settings file as a Windows editor saves it: the mark of UTF-8, line ends of CRLF, a tab for each step in, and a `hooks` object with nothing in it. Only a Windows reads past the mark
/// (`os_fs::drop_text_mark`: a Unix leaves the text as it is, so a file that begins with it is no JSON there and the verb says so), which is why the file of a Unix has no mark in it.
#[cfg(windows)]
const AS_SAVED: &[u8] = b"\xEF\xBB\xBF{\r\n\t\"theme\": \"dark\",\r\n\t\"hooks\": {}\r\n}\r\n";
#[cfg(not(windows))]
const AS_SAVED: &[u8] = b"{\r\n\t\"theme\": \"dark\",\r\n\t\"hooks\": {}\r\n}\r\n";

#[test]
fn the_copy_of_the_settings_is_the_file_as_the_person_had_it_after_the_install_the_uninstall_and_the_install_again() {
    let root = Scratch::new("hooks-first-copy");
    root.create();
    let file = root.join("settings.json");
    std::fs::write(&file, AS_SAVED).unwrap();
    let copy = backup_path(&file);
    for (verb, after) in [("install", "the install"), ("uninstall", "the uninstall that follows it"), ("install", "the install that follows that")] {
        let (lines, problem) = claude_command_at_for(&file, verb, false, None);
        assert_eq!(problem, None, "{after}: {lines:?}");
        assert_eq!(std::fs::read(&copy).unwrap(), AS_SAVED, "after {after} the copy is the file as the person had it, every byte of it: the mark, the line ends and the tabs");
    }
    // What was written is Cursio's own layout, which is why the first copy is worth keeping.
    let written = std::fs::read(&file).unwrap();
    assert!(!written.starts_with(&[0xEF, 0xBB, 0xBF]) && !written.contains(&b'\r') && !written.contains(&b'\t'), "{:?}", String::from_utf8_lossy(&written));
    let value: serde_json::Value = serde_json::from_slice(&written).unwrap();
    assert_eq!(value["theme"], "dark", "what the person had is still there");
    assert!(value["hooks"].as_object().is_some_and(|hooks| !hooks.is_empty()), "and Cursio's hooks are in again");
}
