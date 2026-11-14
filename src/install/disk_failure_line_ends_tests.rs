//! A config that a person's own program saved with CRLF at every line end (Notepad does) is changed with CRLF at every line end, and a
//! save that changes nothing leaves its bytes alone. `toml_edit` prints every line end as LF: one setting turned every line of the file
//! into another kind of line end, so that the person's program showed the whole file as changed, and a save that changed nothing was
//! still written, with a copy of the file kept beside it. Every file is in a folder of the test's own.

use super::*;
use crate::atomic_file::kit;
use crate::config_edit::{Change, save_in};

const MINE: &str = "# mine\r\ntheme = \"dark\"\r\n\r\n# my font\r\nfont_size = 14\r\n";

#[test]
fn a_config_with_crlf_line_ends_is_changed_with_crlf_line_ends_and_the_copy_is_the_file_as_it_was() {
    let dir = kit::folder("install-config-crlf");
    let path = dir.join("config.toml");
    std::fs::write(&path, MINE).unwrap();
    let wrote = save_in(&path, &[Change::AddProgram("my-agent".to_string())]).expect("a config with CRLF line ends is not refused");
    let Wrote::Changed { backup: Some(backup) } = wrote else { panic!("not changed, with a copy: {wrote:?}") };
    let now = std::fs::read_to_string(&path).unwrap();
    assert_eq!(now, format!("{MINE}agent_programs = [\"my-agent\"]\r\n"), "their lines as they were, and the new one ends as theirs do");
    assert_eq!(std::fs::read_to_string(backup).unwrap(), MINE, "the copy is the file as it was");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_save_that_changes_nothing_in_a_config_with_a_mark_and_crlf_line_ends_writes_nothing() {
    let dir = kit::folder("install-config-crlf-nothing");
    let path = dir.join("config.toml");
    let mut bytes = b"\xEF\xBB\xBF".to_vec();
    bytes.extend(MINE.as_bytes());
    std::fs::write(&path, &bytes).unwrap();
    let wrote = save_in(&path, &[Change::Unset { table: "", key: "no_such_key" }]).unwrap();
    assert!(matches!(wrote, Wrote::Nothing), "a save that changes nothing wrote the file: {wrote:?}");
    assert_eq!(std::fs::read(&path).unwrap(), bytes, "the file is as it was, mark and line ends");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "a copy was kept of a change that was not made");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_config_with_crlf_line_ends_and_a_mistake_in_it_is_refused_at_the_line_of_the_mistake_and_left_as_it_was() {
    let dir = kit::folder("install-config-crlf-mistake");
    let path = dir.join("config.toml");
    let twice = "# mine\r\ntheme = \"dark\"\r\nfont_size = 14\r\ntheme = \"light\"\r\n";
    std::fs::write(&path, twice).unwrap();
    let said = save_in(&path, &[Change::AddProgram("my-agent".to_string())]).unwrap_err();
    assert!(said.contains("has a mistake at line 4"), "{said}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), twice);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no copy and no new file");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_helper_that_keeps_crlf_line_ends_changes_text_that_has_one_kind_of_line_end_and_nothing_else() {
    // Both kinds in one text: there is no one kind to keep, and the editor is given the text and its answer is taken as it is.
    let mixed = "# mine\r\ntheme = \"dark\"\nfont_size = 14\r\n";
    let given = crate::atomic_file::edit_keeping_line_ends(mixed, |text| Ok::<_, String>(format!("{text}!"))).unwrap();
    assert_eq!(given, format!("{mixed}!"));
    let all_crlf = crate::atomic_file::edit_keeping_line_ends(MINE, |text| {
        assert!(!text.contains('\r'), "the editor is given LF: {text:?}");
        Ok::<_, String>(format!("{text}x = 1\n"))
    })
    .unwrap();
    assert_eq!(all_crlf, format!("{MINE}x = 1\r\n"));
    let all_lf = crate::atomic_file::edit_keeping_line_ends("a\nb\n", |text| Ok::<_, String>(format!("{text}c\n"))).unwrap();
    assert_eq!(all_lf, "a\nb\nc\n");
    // An editor that refuses gives its reason as it is.
    let refused = crate::atomic_file::edit_keeping_line_ends(MINE, |_| Err::<String, _>("no".to_string()));
    assert_eq!(refused, Err("no".to_string()));
}
