//! A settings file that a Windows program saved: with the byte-order mark of UTF-8 in front of its text (read whole, and written back
//! without the mark, which an agent's own JSON parser would not take either), or as UTF-16 (refused in words, and left as it was).

use super::*;
use crate::testkit::scratch::Scratch;

/// The bytes that PowerShell 5.1 writes for `"..." > file`: UTF-16, little-endian, with its mark.
fn utf16le(text: &str) -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xFE];
    for unit in text.encode_utf16() {
        bytes.extend(unit.to_le_bytes());
    }
    bytes
}

#[test]
fn a_settings_file_with_a_mark_in_front_is_read_whole_and_written_back_without_it() {
    let root = Scratch::new("install-utf8-mark");
    root.create();
    let file = root.join("settings.json");
    std::fs::write(&file, b"\xEF\xBB\xBF{\r\n  \"theme\": \"dark\"\r\n}\r\n").unwrap();
    let said = read_for_status(&file).unwrap().unwrap();
    assert!(said.starts_with('{'), "the mark is no character of the text: {said:?}");
    let done = rewrite(&file, |before| {
        let mut settings: serde_json::Value = serde_json::from_str(before.unwrap()).map_err(|error| error.to_string())?;
        settings["statusLine"] = serde_json::json!({ "type": "command" });
        Ok(Some(serde_json::to_string_pretty(&settings).unwrap()))
    });
    assert_eq!(done.map(|_| ()), Ok(()), "a settings file with a mark in front is not `not valid JSON`");
    let bytes = std::fs::read(&file).unwrap();
    assert!(!bytes.starts_with(&[0xEF, 0xBB, 0xBF]), "what is written has no mark");
    let written: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(written["theme"], "dark", "what the person had is kept");
    assert_eq!(written["statusLine"]["type"], "command");
}

#[test]
fn a_settings_file_saved_as_utf16_is_refused_in_words_and_is_left_as_it_was() {
    let root = Scratch::new("install-utf16");
    root.create();
    let file = root.join("settings.json");
    let original = utf16le("{\"theme\": \"dark\"}");
    std::fs::write(&file, &original).unwrap();
    for refusal in [read_for_status(&file).map(|_| ()), rewrite(&file, |_| Ok(Some("{}".to_string()))).map(|_| ())] {
        let said = refusal.unwrap_err();
        assert!(said.contains("saved as UTF-16"), "the words say how the file is saved: {said}");
        assert!(said.contains("settings.json"), "the words name the file: {said}");
    }
    assert_eq!(std::fs::read(&file).unwrap(), original, "a file that is not read is not written over");
}
