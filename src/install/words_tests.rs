//! What a person is told when the settings of an agent cannot be read or written: where a text stops being JSON, and the cause of a
//! failure of the disk in plain words (`permission was denied`, `it is a folder, not a file`), never the system's `(os error 13)` or a
//! parser's own sentence. Every file is in a folder of the test's own.

use super::*;
use crate::mcp_setup::{Agent, Listed, listed_in};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-words-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The super-user writes where a folder says nobody may, so a test of a refused write cannot be shown by one.
#[cfg(unix)]
fn is_super_user() -> bool {
    // SAFETY: `geteuid` only reads the credentials of this process.
    unsafe { libc::geteuid() == 0 }
}

#[test]
fn a_text_that_is_not_json_says_where_it_stops_and_not_in_the_parsers_words() {
    let said = parse_json(Some("{ no")).unwrap_err();
    assert!(said.starts_with("is not valid JSON (line 1, column "), "{said}");
    assert!(said.ends_with(')') && !said.contains("expected") && !said.contains(" at line "), "{said}");
    let said = parse_json(Some("{\"a\": 1,\n \"b\": }")).unwrap_err();
    assert!(said.starts_with("is not valid JSON (line 2, column "), "{said}");
}

#[cfg_attr(windows, ignore = "reading a folder as a file is answered with access denied (error 5) on Windows, so the words say permission was denied and not that it is a folder")]
#[test]
fn a_list_of_servers_that_is_not_json_says_where_it_stops_for_both_shapes_of_file() {
    let dir = folder("listed");
    let path = dir.join("agent.json");
    std::fs::write(&path, "{ no").unwrap();
    for (n, agent) in [Agent::Claude, Agent::OpenCode].into_iter().enumerate() {
        let Listed::Unreadable(said) = listed_in(agent, &path) else { panic!("agent {n} did not say that the file is unreadable") };
        assert!(said.starts_with("is not valid JSON (line 1, column "), "agent {n}: {said}");
        assert!(!said.contains("expected") && !said.contains(" at line "), "agent {n}: {said}");
    }
    // A folder where the file should be is not read as one, and the cause is not the system's number.
    let Listed::Unreadable(said) = listed_in(Agent::Claude, &dir) else { panic!("a folder was read as a file") };
    assert_eq!(said, "it is a folder, not a file");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg_attr(windows, ignore = "reading a folder as a file is answered with access denied (error 5) on Windows, so the words say permission was denied and not that it is a folder")]
#[test]
fn a_settings_file_that_cannot_be_read_says_why_in_plain_words() {
    let dir = folder("read");
    // A folder where the file should be.
    let said = rewrite_with(&dir, |_| Ok(Some("{}".to_string())), Backup::Each).expect_err("a folder is not a settings file");
    assert_eq!(said, format!("cannot read {}: it is a folder, not a file", dir.display()));
    // A file where a folder should be.
    let file = dir.join("not-a-folder");
    std::fs::write(&file, "x").unwrap();
    let inside = file.join("settings.json");
    let said = rewrite_with(&inside, |_| Ok(Some("{}".to_string())), Backup::Each).expect_err("nothing is inside a file");
    assert_eq!(said, format!("cannot read {}: part of the path is not a folder", inside.display()));
    // The look that changes nothing and the look at how it stands say the same.
    let said = change(&inside, true, |_| Ok(None)).err().expect("a dry look cannot read it either");
    assert_eq!(said, format!("cannot read {}: part of the path is not a folder", inside.display()));
    let said = read_for_status(&dir).unwrap_err();
    assert_eq!(said, format!("cannot read {}: it is a folder, not a file", dir.display()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_settings_file_that_cannot_be_written_says_why_and_that_it_was_left_as_it_was() {
    if is_super_user() {
        return;
    }
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt as _;
    let dir = folder("write");
    let path = dir.join("settings.json");
    std::fs::write(&path, "{}\n").unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    let said = rewrite_with(&path, |_| Ok(Some("{\"a\": 1}\n".to_string())), Backup::Each);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    let said = said.expect_err("a folder that nobody may write in is not written in");
    assert_eq!(said, format!("cannot write {}: permission was denied; nothing was changed", path.display()));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}\n", "the file is as it was");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg_attr(windows, ignore = "reading a folder as a file is answered with access denied (error 5) on Windows, so the words say permission was denied and not that it is a folder")]
#[test]
fn the_status_line_that_was_set_aside_says_why_it_cannot_be_put_back() {
    let dir = folder("status-line");
    // Not JSON: where it stops.
    let aside = dir.join("aside.json");
    std::fs::write(&aside, "{ no").unwrap();
    let said = kept_line(&aside).unwrap_err();
    assert!(said.starts_with("cannot put your status line back: what was set aside in "), "{said}");
    assert!(said.contains(" is not valid JSON (line 1, column ") && !said.contains("expected"), "{said}");
    // A folder where the file should be.
    let said = kept_line(&dir).unwrap_err();
    assert_eq!(said, format!("cannot read {}: it is a folder, not a file", shown(&dir)));
    // A file where a folder should be, for the writing.
    let inside = aside.join("sub").join("kept.json");
    let said = keep_line(&inside, Some(&serde_json::json!({ "type": "command" }))).unwrap_err();
    assert_eq!(said, format!("cannot write {}: part of the path is not a folder", shown(&inside)));
    let _ = std::fs::remove_dir_all(&dir);
}
