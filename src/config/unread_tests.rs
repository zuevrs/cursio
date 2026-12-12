//! A layout file that cannot be read at all gives the window that restores it no tabs and the cause (`State::unread`), and the file is kept either way (`state.json.bad`, or
//! where it is): a window that says nothing lets a person lose the tabs of last time without knowing why. A file that was read, whole or put right, or was not there, says nothing.
//! The files are in a folder of the temporary folder; no window and no server are needed.

use super::*;

fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-unread-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The cause that loading `bytes` as the layout file gives, with the folder to look for what was kept in.
fn why_of(name: &str, bytes: &[u8]) -> (Option<String>, std::path::PathBuf) {
    let dir = folder(name);
    std::fs::write(dir.join("state.json"), bytes).unwrap();
    let loaded = State::load_from(&dir.join("state.json"));
    assert!(loaded.tabs.is_empty(), "{name}: a file that is not read gives no tab");
    (loaded.unread.0, dir)
}

#[test]
fn a_layout_that_is_damaged_says_so_once_and_is_kept_as_it_was() {
    let (why, dir) = why_of("damaged", b"this was never a layout");
    assert!(why.is_some_and(|why| !why.is_empty()), "the window is told why");
    assert_eq!(std::fs::read(dir.join("state.json.bad")).unwrap(), b"this was never a layout", "what was in the file is kept whole");
    // The next start finds no file: it begins with no tabs and says nothing, so the line was said once.
    assert!(State::load_from(&dir.join("state.json")).unread.0.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_layout_that_a_newer_build_wrote_is_told_apart_from_one_that_is_damaged() {
    let (newer, dir) = why_of("newer", format!(r#"{{"version": {}, "tabs": []}}"#, STATE_VERSION + 1).as_bytes());
    assert!(dir.join("state.json.bad").exists(), "it is kept for the build that wrote it");
    let (damaged, other) = why_of("damaged-too", b"<<< not a layout >>>");
    assert!(newer.is_some() && damaged.is_some());
    assert_ne!(newer, damaged, "a person who sees the line knows whether to go back to a newer build");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&other);
}

#[test]
fn a_layout_that_is_no_text_or_is_too_big_says_so_and_is_kept() {
    let (why, dir) = why_of("no-text", &[0xff, 0xfe, 0xfa, 0x00]);
    assert!(why.is_some() && dir.join("state.json.bad").exists(), "no text");
    let _ = std::fs::remove_dir_all(&dir);
    let dir = folder("too-big");
    let path = dir.join("state.json");
    std::fs::File::create(&path).unwrap().set_len(STATE_MOST_BYTES + 1).unwrap();
    let loaded = State::load_from(&path);
    assert!(loaded.unread.0.is_some() && loaded.tabs.is_empty(), "too big");
    assert!(dir.join("state.json.bad").exists(), "and it is kept without being read");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_layout_that_two_starts_in_a_row_did_not_get_through_says_so_too() {
    let dir = folder("loop");
    let path = dir.join("state.json");
    State { server_id: 55, ..State::default() }.save_to(&path).unwrap();
    assert!(State::load_from(&path).unread.0.is_none(), "the first start reads it");
    assert!(State::load_from(&path).unread.0.is_none(), "one start that was cut short is no loop");
    let third = State::load_from(&path);
    assert!(third.unread.0.is_some() && dir.join("state.json.bad").exists(), "the third finds two marks: the layout is set aside, and the window says it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_layout_that_cannot_be_opened_says_why_and_stays_where_it_is() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = folder("shut");
    let path = dir.join("state.json");
    // Written by hand: a layout that this process saved is known to it, and a window that knows its layout takes that for the file it cannot open (`known_of`).
    std::fs::write(&path, r#"{"server_id": 7}"#).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&path).is_ok() {
        // A program that is allowed to read whatever it likes (root) opens it: there is no case to look at.
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    let loaded = State::load_from(&path);
    assert!(loaded.unread.0.is_some_and(|why| !why.is_empty()) && loaded.tabs.is_empty(), "the window is told why");
    assert!(path.exists(), "a file that cannot be opened is left where it is, for the person to mend");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_layout_that_was_read_or_is_not_there_says_nothing() {
    let dir = folder("quiet");
    let path = dir.join("state.json");
    assert!(State::load_from(&path).unread.0.is_none(), "a first start has no file");
    State { server_id: 7, ..State::default() }.save_to(&path).unwrap();
    assert!(State::load_from(&path).unread.0.is_none(), "a whole file");
    let _ = std::fs::remove_dir_all(&dir);
}
