//! The last look at a file before its new one takes its place (`rewrite_pausing`). The first look is made before the copy that is kept beside the file, and the copy of a
//! big file takes a while: an agent that saves its own settings in that time must not have its file written over by one that was made from what it had before.

use super::*;
use crate::atomic_file::kit;
use crate::testkit::scratch::names_in;

const HAD: &str = "{\"theme\": \"dark\"}\n";
const SAVED_BY_THE_AGENT: &str = "{\"theme\": \"dark\", \"model\": \"sonnet\"}\n";

fn hooks_added(_: Option<&str>) -> Result<Option<String>, String> {
    Ok(Some("{\"theme\": \"dark\", \"hooks\": {}}\n".to_string()))
}

#[test]
fn a_file_that_the_agent_saved_while_its_copy_was_being_made_is_not_written_over() {
    for (way, keep) in [("the first copy", Backup::First), ("a copy of every change", Backup::Each)] {
        let dir = kit::folder("saved-while-copying");
        let file = dir.join("settings.json");
        std::fs::write(&file, HAD).unwrap();
        let mut saved = 0;
        let told = rewrite_pausing(&file, hooks_added, keep, &mut || {
            saved += 1;
            std::fs::write(&file, SAVED_BY_THE_AGENT).unwrap();
        });
        assert!(told.is_err(), "{way}: a change made from the file as it was before the agent saved it was written: {told:?}");
        assert_eq!(saved, 1, "{way}: the agent saved once, between the copy and the rename");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), SAVED_BY_THE_AGENT, "{way}: what the agent saved is not what is in the file");
        if matches!(keep, Backup::First) {
            assert_eq!(names_in(&dir), ["settings.json"], "{way}: a copy of a change that was not made is not left beside the file");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_file_that_nobody_saved_while_its_copy_was_being_made_is_written_and_its_copy_is_the_file_as_it_was() {
    let dir = kit::folder("quiet-copy");
    let file = dir.join("settings.json");
    std::fs::write(&file, HAD).unwrap();
    let mut looked = 0;
    let wrote = rewrite_pausing(&file, hooks_added, Backup::First, &mut || looked += 1).unwrap();
    assert_eq!(looked, 1);
    let Wrote::Changed { backup: Some(backup) } = wrote else { panic!("{wrote:?}") };
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), HAD);
    assert!(std::fs::read_to_string(&file).unwrap().contains("hooks"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_at_the_name_of_the_first_copy_is_no_copy_and_the_change_is_refused() {
    let dir = kit::folder("copy-is-a-folder");
    let file = dir.join("settings.json");
    std::fs::write(&file, HAD).unwrap();
    let copy = backup_path(&file);
    std::fs::create_dir(&copy).unwrap();
    let told = rewrite_keeping_first(&file, hooks_added);
    let said = told.expect_err("a change that cannot keep a copy of the file as it was is written all the same");
    assert!(said.contains(copy.file_name().unwrap().to_str().unwrap()), "the words name the copy that cannot be made: {said}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), HAD, "a change that cannot keep its copy is not made");
    assert!(copy.is_dir(), "what stands at the name is not touched");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_pipe_at_the_name_of_the_first_copy_is_taken_away_and_the_copy_is_made() {
    let dir = kit::folder("copy-is-a-pipe");
    let file = dir.join("settings.json");
    std::fs::write(&file, HAD).unwrap();
    let copy = backup_path(&file);
    let at = std::ffi::CString::new(copy.to_str().unwrap()).unwrap();
    // SAFETY: `at` is a string that ends in NUL and lives through the call, and the mode is a plain number.
    assert_eq!(unsafe { libc::mkfifo(at.as_ptr(), 0o600) }, 0, "a pipe is made at {}", copy.display());
    let wrote = rewrite_keeping_first(&file, hooks_added).unwrap();
    let Wrote::Changed { backup: Some(backup) } = wrote else { panic!("{wrote:?}") };
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), HAD, "the copy that is said to be kept is the file as it was");
    assert!(std::fs::read_to_string(&file).unwrap().contains("hooks"));
    let _ = std::fs::remove_dir_all(&dir);
}
