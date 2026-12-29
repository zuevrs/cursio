//! The patch file of dsh that has nothing in it but Cursio's block goes when the block comes out, and is kept beside as it was
//! (`.cursio-backup`). The copy is made whole or not at all, with the mode that the file had, and is on the disk before the file is
//! removed (`atomic_file::write`, as b54 did for the files of the hooks): with a plain copy the removal could follow one that was not on
//! the disk, and the person's file would be gone with only a part of it left (b101). Every file is in a folder of the test's own.

use super::*;
use crate::atomic_file::kit;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[cfg(unix)]
fn mode_of(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[cfg(unix)]
#[test]
fn the_file_that_goes_is_kept_whole_with_its_mode_and_is_on_the_disk_before_it_is_removed() {
    let dir = kit::folder("dsh-kept");
    let patch = dir.join(plugins::dsh::PATCH_FILE);
    std::fs::write(&patch, plugins::dsh::block()).unwrap();
    crate::os_fs::set_mode(&patch, 0o640).unwrap();

    let before = kit::synced_here();
    let (lines, problem) = dsh_command_in(&dir, "uninstall", false);
    assert!(problem.is_none(), "{problem:?}");
    assert!(lines[0].contains("nothing else was in it, so the file is gone"), "{lines:?}");
    assert_eq!(kit::synced_here() - before, 1, "the copy is on the disk before the file is removed");
    assert!(!patch.exists());
    let backup = backup_path(&patch);
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), plugins::dsh::block(), "the file as it was");
    assert_eq!(mode_of(&backup), 0o640, "the copy has the mode that the file had");
    assert_eq!(names_in(&dir), ["cordis.patch.yml.cursio-backup"], "no piece of the copy is left");
    let _ = std::fs::remove_dir_all(&dir);
}

// MENDED to the new fact (b4894): a copy that is there from an earlier change STAYS when the file that goes is removed. The old pin said that it was replaced by the whole
// file that goes, which is Cursio's block and nothing else: the copy that was there is the one of the first change, the file as the person had it before Cursio touched it,
// and the rule everywhere else in this file is that the first copy is the one that is kept (`the_copy_beside_a_patch_file_that_stays_is_the_one_of_the_first_change_...`).
#[test]
fn a_copy_that_is_there_from_an_earlier_change_stays_when_the_file_that_holds_only_cursios_block_goes() {
    let dir = kit::folder("dsh-kept-again");
    let patch = dir.join(plugins::dsh::PATCH_FILE);
    std::fs::write(&patch, plugins::dsh::block()).unwrap();
    std::fs::write(backup_path(&patch), THEIRS).unwrap();
    let (lines, problem) = dsh_command_in(&dir, "uninstall", false);
    assert!(problem.is_none(), "{problem:?}");
    assert!(!patch.exists());
    assert_eq!(std::fs::read_to_string(backup_path(&patch)).unwrap(), THEIRS, "the copy of the first change is the one that is kept");
    // The line does not say that the copy is the file as it was now: it is the file as it was before the first change.
    assert!(lines[0].contains("nothing else was in it, so the file is gone"), "{lines:?}");
    assert!(lines[0].contains("the copy from before Cursio's first change is kept in"), "{lines:?}");
    assert!(!lines[0].contains("as it was, it is kept"), "{lines:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// What a person wrote in their patch file before Cursio first changed it (b4623).
const THEIRS: &str = "# my patches\n- insert:\n    - id: mine\n      name: ./mine.mjs\n\n# and this\n- remove: [other]\n";

#[test]
fn the_copy_beside_a_patch_file_that_stays_is_the_one_of_the_first_change_through_uninstall_and_install_again() {
    let dir = kit::folder("dsh-kept-first");
    let patch = dir.join(plugins::dsh::PATCH_FILE);
    std::fs::write(&patch, THEIRS).unwrap();
    let kept = || std::fs::read(backup_path(&patch)).unwrap();
    let (_, problem) = dsh_command_in(&dir, "install", false);
    assert!(problem.is_none(), "{problem:?}");
    assert_eq!(kept(), THEIRS.as_bytes(), "the file as it was before Cursio first changed it, to the byte");
    // The block comes out and goes in again, and the copy is still the person's own: a copy made again at each change was the file with Cursio's block by the second.
    for verb in ["uninstall", "install", "uninstall"] {
        let (_, problem) = dsh_command_in(&dir, verb, false);
        assert!(problem.is_none(), "{verb}: {problem:?}");
        assert_eq!(kept(), THEIRS.as_bytes(), "{verb}: the first copy stays");
    }
    assert_eq!(std::fs::read(&patch).unwrap(), THEIRS.as_bytes(), "and the file itself is as the person had it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_copy_that_cannot_be_completed_leaves_the_file_where_it_was_and_says_why_in_the_disks_words() {
    let dir = kit::folder("dsh-kept-refused");
    let patch = dir.join(plugins::dsh::PATCH_FILE);
    std::fs::write(&patch, plugins::dsh::block()).unwrap();
    // A folder where the copy should be: nothing can be made there.
    std::fs::create_dir_all(backup_path(&patch)).unwrap();

    let before = kit::synced_here();
    let (lines, problem) = dsh_command_in(&dir, "uninstall", false);
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(problem, Some(format!("cannot remove {}: it is a folder, not a file", patch.display())));
    assert_eq!(kit::synced_here() - before, 0, "a copy that could not be made waited for nothing");
    assert_eq!(std::fs::read_to_string(&patch).unwrap(), plugins::dsh::block(), "the file is where it was, as it was");
    assert_eq!(names_in(&dir), ["cordis.patch.yml", "cordis.patch.yml.cursio-backup"], "no staging file or piece is left");
    let _ = std::fs::remove_dir_all(&dir);
}
