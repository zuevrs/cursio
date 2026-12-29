//! The address that an attached file goes in. Gemini CLI opens what stands after `file://` in the address of a `resource_link` as a path as it is, with no undoing of `%XX` (READ in the source of
//! 0.73.0: `resolvePrompt` cuts `file://` off and `resolveAtCommandPath` looks the rest up on the disk), so its card has the engine write the path itself there
//! (`VendorAcpQuirks::plain_link_address`) and every other agent is given the address as `wire::file_uri` writes it.
//!
//! The lines are the stand-in's own and no agent runs here. No real run of Gemini CLI has attached a file whose name needs escaping, so that it opens the path as it is rests on its source and not on a
//! recording; what these tests pin is what the engine sends.

use super::dialect_helpers::thread_of;
use super::gemini_dialect::{hello, session};
use super::*;
use crate::vendors::VendorId;
use std::path::{Path, PathBuf};

/// The first eight bytes of a PNG, which is what the engine reads of a file to know that it is a picture.
pub(super) const PNG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

/// A path as the plain address writes it after `file://`: on Windows a slash for each backslash, and on any other system as it is.
pub(super) fn slashed(path: &Path) -> String {
    let spelled = path.to_string_lossy().into_owned();
    if cfg!(windows) { spelled.replace('\\', "/") } else { spelled }
}

/// A Thread of `vendor` that is up: Gemini CLI with its own answers, any other card with the stand-in's.
pub(super) fn up_as(vendor: VendorId) -> Talk {
    let mut talk = Talk::new(thread_of(vendor));
    if vendor == VendorId::Gemini {
        talk.ev(Ev::Start);
        talk.hears(hello(1));
    } else {
        up_with(&mut talk, json!({}));
    }
    let new = talk.sent.iter().find(|frame| frame["method"] == "session/new").map(|frame| frame["id"].clone());
    let new = new.unwrap_or_else(|| panic!("no session/new in {:?}", talk.sent_methods()));
    talk.hears(json!({"jsonrpc": "2.0", "id": new, "result": session()}));
    talk.heard();
    talk
}

/// A folder with a space in its name and, in it, a note and a picture whose names have a space and a letter beyond ASCII.
fn files_of(index: usize) -> (PathBuf, PathBuf) {
    let dir = crate::testkit::scratch::fresh(&format!("link-address-{index}")).join("my folder");
    std::fs::create_dir_all(&dir).unwrap();
    let (note, picture) = (dir.join("notes \u{e9}.txt"), dir.join("shot \u{e9}.png"));
    std::fs::write(&note, "some notes").unwrap();
    std::fs::write(&picture, PNG).unwrap();
    (note, picture)
}

/// The blocks of the prompt that `vendor`'s Thread sent for the words "read these" and the files `files`.
pub(super) fn blocks_sent(vendor: VendorId, files: &[&PathBuf]) -> Vec<Value> {
    let mut talk = up_as(vendor);
    talk.says(chat::Input::Say { text: "read these".into(), files: files.iter().map(|file| file.to_string_lossy().into_owned()).collect() });
    let prompt = talk.sent.iter().rev().find(|frame| frame["method"] == "session/prompt").map_or(Value::Null, |frame| frame["params"]["prompt"].clone());
    prompt.as_array().cloned().unwrap_or_default()
}

#[test]
fn gemini_is_given_the_path_of_an_attached_file_as_it_is_after_the_scheme_and_not_its_escaped_spelling() {
    let (note, picture) = files_of(0);
    let blocks = blocks_sent(VendorId::Gemini, &[&note, &picture]);
    assert_eq!(blocks[0], json!({"type": "text", "text": "read these"}), "{blocks:?}");
    assert_eq!(
        blocks[1],
        json!({"type": "resource_link", "uri": format!("file://{}", slashed(&note)), "name": "notes \u{e9}.txt", "size": 10, "mimeType": "text/plain"}),
        "{blocks:?}"
    );
    let uri = blocks[1]["uri"].as_str().unwrap();
    assert!(!uri.contains('%') && uri.contains("my folder/notes \u{e9}.txt"), "{uri}");
    // A picture is no link: its bytes are in the message, and nothing of this changes it.
    assert_eq!(blocks[2]["type"], "image", "{blocks:?}");
    assert_eq!(blocks[2]["mimeType"], "image/png", "{blocks:?}");
    assert_eq!(blocks.len(), 3, "{blocks:?}");
}

#[test]
fn every_other_agent_is_given_the_address_as_an_address_with_the_space_and_the_letter_written_as_bytes() {
    let (note, _) = files_of(1);
    for vendor in [VendorId::Droid, VendorId::Hermes, VendorId::Grok, VendorId::OpenCode] {
        let blocks = blocks_sent(vendor, &[&note]);
        let link = blocks.iter().find(|block| block["type"] == "resource_link").unwrap_or_else(|| panic!("{}: {blocks:?}", vendor.spec().key));
        let uri = link["uri"].as_str().unwrap();
        assert_eq!(uri, crate::acp::file_uri(&note), "{}", vendor.spec().key);
        assert!(uri.contains("my%20folder/notes%20%C3%A9.txt"), "{}: {uri}", vendor.spec().key);
    }
}

#[test]
fn only_the_card_of_gemini_cli_asks_for_the_path_as_it_is() {
    for vendor in VendorId::ALL {
        assert_eq!(vendor.spec().acp_quirks.plain_link_address(), vendor == VendorId::Gemini, "{}", vendor.spec().key);
    }
}

#[cfg(not(windows))]
#[test]
fn the_plain_address_is_the_path_after_two_slashes_and_the_same_as_the_escaped_one_where_nothing_needs_escaping() {
    use crate::acp::wire::plain_file_uri;
    assert_eq!(plain_file_uri(Path::new("/work/my app/\u{e9}.png")).as_deref(), Some("file:///work/my app/\u{e9}.png"));
    assert_eq!(plain_file_uri(Path::new("/work/100%/a#b.txt")).as_deref(), Some("file:///work/100%/a#b.txt"));
    for path in ["/work/notes.txt", "/Users/me/src/a_b-c/main.rs", "/tmp/x"] {
        assert_eq!(plain_file_uri(Path::new(path)), Some(crate::acp::file_uri(Path::new(path))), "{path}");
    }
}

#[cfg(windows)]
#[test]
fn the_plain_address_of_a_path_of_windows_keeps_its_drive_and_takes_slashes() {
    use crate::acp::wire::plain_file_uri;
    assert_eq!(plain_file_uri(Path::new(r"C:\work\my app\a.png")).as_deref(), Some("file://C:/work/my app/a.png"));
    assert_eq!(plain_file_uri(Path::new(r"\\?\C:\work\a.png")).as_deref(), Some("file://C:/work/a.png"));
    assert_eq!(plain_file_uri(Path::new(r"\\server\share\a.png")).as_deref(), Some("file:////server/share/a.png"));
    assert_eq!(plain_file_uri(Path::new(r"\\?\UNC\server\share\a.png")).as_deref(), Some("file:////server/share/a.png"));
}
