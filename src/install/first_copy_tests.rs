//! The copy that is kept beside an agent's file when Cursio changes it (`Backup::First` at the first change, `Backup::Each` at every one)
//! is made whole or not at all and is on the disk before the file is replaced: a copy that was cut in the middle and stayed would be
//! one that `!backup.exists()` never replaces, and a power cut after the rename would take the one whole copy of what the person had
//! (b54). Every file is in a folder of the test's own.

use super::*;
use crate::atomic_file::kit;
use crate::testkit::scratch::names_in;
#[cfg(unix)]
use crate::testkit::small::mode_of;

fn say(text: &str) -> impl FnOnce(Option<&str>) -> Result<Option<String>, String> + '_ {
    move |_| Ok(Some(text.to_string()))
}

#[test]
fn the_copy_of_the_first_change_is_whole_has_the_mode_of_the_file_and_is_on_the_disk_before_the_file_is_replaced() {
    let dir = kit::folder("first-copy");
    let file = dir.join("settings.json");
    std::fs::write(&file, "{\"theme\": \"dark\"}\n").unwrap();
    crate::os_fs::set_mode(&file, 0o640).unwrap();
    let before = kit::synced_here();
    let wrote = rewrite_keeping_first(&file, say("{\"theme\": \"light\"}\n")).unwrap();
    let Wrote::Changed { backup: Some(backup) } = wrote else { panic!("{wrote:?}") };
    // The copy is named from the file as the system knows it (a temp folder is a link on a Mac).
    assert_eq!(backup, backup_path(&crate::os_fs::canonical(&file).unwrap()));
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), "{\"theme\": \"dark\"}\n");
    // A mode is a Unix's: a Windows has none to read back.
    #[cfg(unix)]
    assert_eq!(mode_of(&backup), 0o640, "the copy has the mode that the file had, from its first byte");
    assert_eq!(kit::synced_here() - before, 1, "the copy is on the disk before the file takes its new place");
    assert_eq!(names_in(&dir), ["settings.json", "settings.json.cursio-backup"], "no piece of the copy is left beside them");

    // The next change leaves the first copy as it is, and makes no copy to wait for.
    let before = kit::synced_here();
    rewrite_keeping_first(&file, say("{\"theme\": \"blue\"}\n")).unwrap();
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), "{\"theme\": \"dark\"}\n", "the file as it was before Cursio first changed it");
    assert_eq!(kit::synced_here() - before, 0);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{\"theme\": \"blue\"}\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_copy_of_every_change_is_the_file_before_that_change_and_is_whole_as_well() {
    let dir = kit::folder("each-copy");
    let file = dir.join("mcp.json");
    std::fs::write(&file, "one\n").unwrap();
    let before = kit::synced_here();
    rewrite(&file, say("two, which is longer\n")).unwrap();
    rewrite(&file, say("3\n")).unwrap();
    let backup = backup_path(&file);
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), "two, which is longer\n", "the copy is of the file as it was before the last change");
    // Three waits, and the pin is mended to the new fact and not loosened: the first change has no earlier copy and makes one (1), and the second sets that earlier copy aside under a second name before the new
    // copy takes its place (2), so that the last whole copy of what the person had is on the disk twice while the file is replaced. Each copy is still on the disk once, and the aside goes when the file is replaced.
    assert_eq!(kit::synced_here() - before, 3, "each copy is on the disk once, and so is the earlier copy that is set aside before it is written over");
    assert_eq!(names_in(&dir), ["mcp.json", "mcp.json.cursio-backup"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_is_not_there_has_no_copy_to_wait_for_and_a_copy_that_cannot_be_made_stops_the_change() {
    let dir = kit::folder("no-copy");
    let file = dir.join("new.json");
    let before = kit::synced_here();
    assert_eq!(rewrite_keeping_first(&file, say("first\n")).unwrap(), Wrote::Changed { backup: None });
    assert_eq!(kit::synced_here() - before, 0, "a new file has no copy");
    // A folder where the copy should be: nothing can be made there, so the file is as it was and nothing is left.
    let old = dir.join("old.json");
    std::fs::write(&old, "as it was\n").unwrap();
    std::fs::create_dir_all(backup_path(&old)).unwrap();
    let before = kit::synced_here();
    let told = rewrite(&old, say("changed\n")).unwrap_err();
    assert!(told.contains("nothing was changed"), "{told}");
    assert_eq!(std::fs::read_to_string(&old).unwrap(), "as it was\n");
    assert_eq!(names_in(&dir), ["new.json", "old.json", "old.json.cursio-backup"], "no staging file or piece is left");
    assert_eq!(kit::synced_here() - before, 0, "a copy that could not be made waited for nothing");
    let _ = std::fs::remove_dir_all(&dir);
}
